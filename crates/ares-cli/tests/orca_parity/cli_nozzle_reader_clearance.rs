//! `OrcaSlicer.cpp:6579,6644-6659,6724-6766`: extruder printable-area
//! filament restrictions on plates, mixed filaments and auto modes.
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const X2D: &[u8] = include_bytes!("../../../../tests/parity/nozzle-reader-clearance/x2d.3mf");
const LEFT: &[u8] = include_bytes!("../../../../tests/parity/nozzle-reader-clearance/left.3mf");
const TWO: &[u8] = include_bytes!("../../../../tests/parity/nozzle-reader-clearance/two.3mf");
const MIXED: &[u8] = include_bytes!("../../../../tests/parity/nozzle-reader-clearance/mixed.3mf");
const MIXED_SHORT_MATRIX: &[u8] =
    include_bytes!("../../../../tests/parity/nozzle-reader-clearance/mixed-short-matrix.3mf");

#[test]
fn auto_left_object_refused_without_nozzle_override() {
    compare("auto-left", LEFT, &["--slice", "1"]);
}

#[test]
fn auto_left_object_refused_with_nozzle_override() {
    compare(
        "auto-left-nd1",
        LEFT,
        &["--slice", "1", "--nozzle-diameter", "0.4"],
    );
}

#[test]
fn auto_control_slices_like_native() {
    compare("auto-control", X2D, &["--slice", "1"]);
}

#[test]
fn plate_two_manual_map_slices_like_native() {
    compare(
        "plate-two",
        TWO,
        &[
            "--slice",
            "2",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2,1,1",
        ],
    );
}

#[test]
fn all_plates_manual_map_slices_like_native() {
    compare(
        "all-plates",
        TWO,
        &[
            "--slice",
            "0",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2,1,1",
        ],
    );
}

#[test]
fn plate_two_disallowed_map_refused_like_native() {
    compare(
        "plate-two-refused",
        TWO,
        &[
            "--slice",
            "2",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "1,1,1",
        ],
    );
}

#[test]
fn all_plates_disallowed_map_refused_like_native() {
    compare(
        "all-plates-refused",
        TWO,
        &[
            "--slice",
            "0",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "1,1,1",
        ],
    );
}

#[test]
fn mixed_disallowed_mapping_reports_filament_index_like_native() {
    compare(
        "mixed-m2111",
        MIXED,
        &[
            "--slice",
            "1",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2,1,1,1",
        ],
    );
}

#[test]
fn mixed_wrong_flush_matrix_size_fails_like_native() {
    compare(
        "mixed-wrong-matrix",
        MIXED_SHORT_MATRIX,
        &[
            "--slice",
            "1",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2,2,1,1",
        ],
    );
}

#[test]
fn mixed_component_map_slices_like_native() {
    compare(
        "mixed-passes",
        MIXED,
        &[
            "--slice",
            "1",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2,2,1,1",
        ],
    );
}

#[test]
fn mixed_disallowed_map_refused_like_native() {
    compare(
        "mixed-refused",
        MIXED,
        &[
            "--slice",
            "1",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "1,1,1,1",
        ],
    );
}

fn compare(label: &str, project: &[u8], flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-nozzle-reader-clearance-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv: Vec<&str> = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["input.3mf"])
        .collect();
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), project).unwrap();
        let code = super::invoke_cli(bin, &cwd, &argv);
        (cwd, code)
    };
    let (native_cwd, native_code) = run(runner.bin(), "native");
    let (ares_cwd, ares_code) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(ares_code, native_code, "exit code: {context}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    assert_eq!(
        super::cli_inventory(&ares_cwd),
        super::cli_inventory(&native_cwd),
        "inventory: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    compare_optional(
        &native_cwd.join("out/plate_1.gcode"),
        &ares_cwd.join("out/plate_1.gcode"),
        |native, ares| {
            compare_ordered_bytes_generator_only(native, ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"))
        },
        &context,
    );
    compare_optional(
        &native_cwd.join("out/plate_2.gcode"),
        &ares_cwd.join("out/plate_2.gcode"),
        |native, ares| {
            compare_ordered_bytes_generator_only(native, ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"))
        },
        &context,
    );
}

fn compare_optional(native: &Path, ares: &Path, compare: impl FnOnce(&[u8], &[u8]), context: &str) {
    match (fs::read(native).ok(), fs::read(ares).ok()) {
        (Some(native), Some(ares)) => compare(&native, &ares),
        (None, None) => {}
        _ => panic!("output presence mismatch: {context}"),
    }
}
