#![cfg(target_os = "linux")]

#[path = "cli_route_options.rs"]
mod route_options;

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::cli_no_check::{inventory, run};
use crate::{
    artifacts,
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const SHARED_MESH_COMPONENTS: &[u8] =
    include_bytes!("../../../../tests/parity/shared-mesh-components.3mf");
const CUBE10_DEGENERATE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-info/cube10-degenerate.stl");
const CUBE10_FLIPPED: &[u8] =
    include_bytes!("../../../../tests/parity/cli-info/cube10-flipped.stl");
const CUBE10_OPEN: &[u8] = include_bytes!("../../../../tests/parity/cli-info/cube10-open.stl");
const DISCONNECTED_INWARD: &[u8] =
    include_bytes!("../../../../tests/parity/stl-closed-import-repair/disconnected-inward.stl");
const EXCLUDED_OPEN: &[u8] =
    include_bytes!("../../../../tests/parity/stl-closed-import-repair/excluded-open.stl");
const IRREGULAR_TETRAHEDRON: &[u8] =
    include_bytes!("../../../../tests/parity/irregular-tetrahedron.stl");
const NON_SYMMETRIC_WEDGE: &[u8] =
    include_bytes!("../../../../tests/parity/non-symmetric-wedge.stl");
const UNKNOWN_ELEMENTS: &[u8] =
    include_bytes!("../../../../tests/parity/cli-info/unknown-elements.3mf");

#[test]
fn cli_info_reports_shared_mesh_components_placement() {
    compare_info(
        "shared-mesh-components",
        &[("shared-mesh-components.3mf", SHARED_MESH_COMPONENTS)],
    );
}

/// Every known element of the main and the sub model stands inside a `<group>`, which no handler
/// knows (`bbs_3mf.cpp:3556-3596, 6009-6048`).
#[test]
fn cli_info_reads_models_inside_unknown_elements() {
    compare_info(
        "unknown-elements",
        &[("unknown-elements.3mf", UNKNOWN_ELEMENTS)],
    );
}

#[test]
fn cli_info_reports_single_stl_model_info() {
    compare_info(
        "single-tetrahedron",
        &[("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON)],
    );
}

#[test]
fn cli_info_reports_second_stl_model_info() {
    compare_info(
        "single-wedge",
        &[("non-symmetric-wedge.stl", NON_SYMMETRIC_WEDGE)],
    );
}

#[test]
fn cli_info_reports_two_inputs_second_first() {
    compare_info(
        "two-inputs",
        &[
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
            ("non-symmetric-wedge.stl", NON_SYMMETRIC_WEDGE),
        ],
    );
}

#[test]
fn cli_info_reports_two_part_disconnected_mesh() {
    compare_info(
        "disconnected-inward",
        &[("disconnected-inward.stl", DISCONNECTED_INWARD)],
    );
}

#[test]
fn cli_info_reports_import_repaired_open_mesh() {
    compare_info("excluded-open", &[("excluded-open.stl", EXCLUDED_OPEN)]);
}

#[test]
fn cli_info_reports_open_cube_open_edges() {
    compare_info("open-cube", &[("cube10-open.stl", CUBE10_OPEN)]);
}

#[test]
fn cli_info_reports_flipped_cube_without_diagnostics() {
    compare_info("flipped-cube", &[("cube10-flipped.stl", CUBE10_FLIPPED)]);
}

#[test]
fn cli_info_reports_degenerate_cube() {
    compare_info(
        "degenerate-cube",
        &[("cube10-degenerate.stl", CUBE10_DEGENERATE)],
    );
}

#[test]
fn cli_info_volume_matches_native_for_seckit_hotend() {
    let input =
        fs::read(repo_root().join("OrcaSlicer/resources/profiles/SecKit/seckit-hotend.stl"))
            .unwrap();
    compare_info("seckit-hotend-volume", &[("seckit-hotend.stl", &input)]);
}

#[test]
fn cli_info_size_matches_native_f64_bounding_box_for_synthetic_obj() {
    let obj = b"\
v 0 9.138266 0
v 10 9.138266 0
v 10 58.860577 0
v 0 58.860577 0
v 0 9.138266 10
v 10 9.138266 10
v 10 58.860577 10
v 0 58.860577 10
f 1 4 3 2
f 5 6 7 8
f 1 2 6 5
f 3 4 8 7
f 1 5 8 4
f 2 3 7 6
";
    compare_info("f64-bbox-synthetic-obj", &[("bbox.obj", obj)]);
}

#[test]
fn cli_info_size_matches_native_f64_bounding_box_for_frog_legs_obj() {
    let input = fs::read(repo_root().join("OrcaSlicer/tests/data/frog_legs.obj")).unwrap();
    compare_info("frog-legs-bbox", &[("frog_legs.obj", &input)]);
}

#[test]
fn cli_info_without_input_prints_nothing() {
    compare_info("no-input", &[]);
}

#[test]
fn cli_info_before_slice_still_slices() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("before-slice");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let input = root.join("block.stl");
    fs::write(&input, super::direct_stl_slice::block_stl(108.0)).unwrap();
    let argv: Vec<OsString> = [
        "--arrange".into(),
        "0".into(),
        "--load-settings".into(),
        presets[..2].join(";").into(),
        "--load-filaments".into(),
        presets[2..].join(";").into(),
        "--outputdir".into(),
        "out".into(),
        "--info".into(),
        "--slice".into(),
        "0".into(),
        input.into(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(native.stderr, b"", "{root:?}");
    assert!(
        String::from_utf8_lossy(&native.stdout).contains("number_of_facets = "),
        "{root:?}"
    );
    let expected = ["out/", "out/plate_1.gcode", "out/result.json"];
    assert_eq!(inventory(&root.join("native/cwd")), expected, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "info stdout differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(inventory(&root.join("ares/cwd")), expected, "{root:?}");
    assert_eq!(
        normalized_gcode(&fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap()),
        normalized_gcode(&fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap()),
        "gcode differs: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}

#[test]
fn cli_slice_degenerate_cube_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("slice-degenerate");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    machine["printable_area"] = serde_json::json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
    fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    let input = root.join("cube10-degenerate.stl");
    fs::write(&input, CUBE10_DEGENERATE).unwrap();
    let argv: Vec<OsString> = [
        "--arrange".into(),
        "0".into(),
        "--load-settings".into(),
        presets[..2].join(";").into(),
        "--load-filaments".into(),
        presets[2..].join(";").into(),
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        input.into(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(native.stderr, b"", "{root:?}");
    let expected = ["out/", "out/plate_1.gcode", "out/result.json"];
    assert_eq!(inventory(&root.join("native/cwd")), expected, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(inventory(&root.join("ares/cwd")), expected, "{root:?}");
    assert_eq!(
        normalized_gcode(&fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap()),
        normalized_gcode(&fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap()),
        "gcode differs: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}

fn compare_info(name: &str, files: &[(&str, &[u8])]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let mut argv: Vec<OsString> = vec!["--info".into()];
    for (filename, input) in files {
        let input_path = root.join(filename);
        fs::write(&input_path, input).unwrap();
        argv.push(input_path.to_string_lossy().into_owned().into());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(native.stderr, b"", "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("native/cwd/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "info stdout differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        ["out/", "result.json"],
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}

fn normalized_gcode(bytes: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"; generated by ") {
            normalized.extend_from_slice(b"; generated by X\n");
        } else {
            normalized.extend_from_slice(line);
        }
    }
    normalized
}

fn root(name: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("cli-info-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}
