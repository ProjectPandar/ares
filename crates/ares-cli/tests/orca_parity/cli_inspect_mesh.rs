#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::cli_no_check::{inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

#[path = "cli_inspect_mesh_loaded.rs"]
mod loaded;

const CUBE10: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const CUBE08: &[u8] = include_bytes!("../../../../tests/parity/cube08.stl");
const IRREGULAR_TETRAHEDRON: &[u8] =
    include_bytes!("../../../../tests/parity/irregular-tetrahedron.stl");
const NON_SYMMETRIC_WEDGE: &[u8] =
    include_bytes!("../../../../tests/parity/non-symmetric-wedge.stl");
const UNEQUAL_END_PRISM: &[u8] = include_bytes!("../../../../tests/parity/unequal-end-prism.stl");
const TWO_OBJECT_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const PRUSA_NONEMPTY: &[u8] =
    include_bytes!("../../../../tests/parity/three-mf-geometry-import/prusa-nonempty.3mf");
const PRUSA_EMPTY: &[u8] =
    include_bytes!("../../../../tests/parity/three-mf-geometry-import/prusa-empty.3mf");
const OTHER_UNKNOWN: &[u8] = include_bytes!(
    "../../../../tests/parity/three-mf-geometry-import/other-unknown-project-config.3mf"
);
const OTHER_EMPTY: &[u8] =
    include_bytes!("../../../../tests/parity/three-mf-geometry-import/other-empty.3mf");
const MALFORMED: &[u8] = include_bytes!(
    "../../../../tests/parity/three-mf-geometry-import/malformed-project-config.3mf"
);
const OTHER_NONEMPTY: &[u8] =
    include_bytes!("../../../../tests/parity/three-mf-geometry-import/other-nonempty.3mf");
const FA_N2SUP: &[u8] = include_bytes!("../../../../tests/parity/cli-arrange-copies/fa-n2sup.3mf");

#[test]
fn cli_inspect_mesh_reports_irregular_tetrahedron_summary() {
    compare_summary(
        "irregular-tetrahedron-stl",
        "irregular-tetrahedron.stl",
        IRREGULAR_TETRAHEDRON,
        1,
        Some(4),
    );
}

#[test]
fn cli_inspect_mesh_reports_non_symmetric_wedge_summary() {
    compare_summary(
        "non-symmetric-wedge-stl",
        "non-symmetric-wedge.stl",
        NON_SYMMETRIC_WEDGE,
        1,
        Some(12),
    );
}

#[test]
fn cli_inspect_mesh_reports_unequal_end_prism_summary() {
    compare_summary(
        "unequal-end-prism-stl",
        "unequal-end-prism.stl",
        UNEQUAL_END_PRISM,
        1,
        Some(8),
    );
}

#[test]
fn cli_inspect_mesh_rejects_incompatible_slice_action() {
    compare_rejection(
        "incompatible-slice",
        CUBE10,
        "cube10.stl",
        &["--inspect-mesh", "--slice", "1"],
        "--inspect-mesh cannot be combined with --slice\n",
    );
}

#[test]
fn cli_inspect_mesh_rejects_missing_input() {
    compare_rejection(
        "missing-input",
        &[],
        "unused.stl",
        &["--inspect-mesh"],
        "--inspect-mesh needs an input file or --load-assemble-list\n",
    );
}

#[test]
fn cli_inspect_mesh_reports_two_stl_inputs() {
    compare_multi_summary(
        "two-stl-inputs",
        &[
            ("cube10.stl", CUBE10),
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
        ],
        &["irregular-tetrahedron.stl", "cube10.stl"],
    );
}

#[test]
fn cli_inspect_mesh_two_stl_inputs_reversed_argv() {
    compare_multi_summary(
        "two-stl-inputs-reversed",
        &[
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
            ("cube10.stl", CUBE10),
        ],
        &["irregular-tetrahedron.stl", "cube10.stl"],
    );
}

#[test]
fn cli_inspect_mesh_reports_saved_project_upward_machine() {
    compare_saved_project_upward_result(
        "inspect-mesh-upward",
        "--inspect-mesh",
        TWO_OBJECT_PROJECT,
    );
}

#[test]
fn cli_inspect_paint_reports_saved_project_upward_machine() {
    compare_saved_project_upward_result(
        "inspect-paint-upward",
        "--inspect-paint",
        TWO_OBJECT_PROJECT,
    );
}

#[test]
fn cli_inspect_mesh_grounds_non_bambu_geometry_imports() {
    for (name, filename, input) in [
        (
            "three-mf-prusa-nonempty",
            "prusa-nonempty.3mf",
            PRUSA_NONEMPTY,
        ),
        ("three-mf-prusa-empty", "prusa-empty.3mf", PRUSA_EMPTY),
        (
            "three-mf-other-unknown",
            "other-unknown-project-config.3mf",
            OTHER_UNKNOWN,
        ),
        ("three-mf-other-empty", "other-empty.3mf", OTHER_EMPTY),
        (
            "three-mf-malformed",
            "malformed-project-config.3mf",
            MALFORMED,
        ),
        (
            "three-mf-other-nonempty",
            "other-nonempty.3mf",
            OTHER_NONEMPTY,
        ),
    ] {
        compare_summary(name, filename, input, 1, Some(12));
    }
}

#[test]
fn cli_info_grounds_non_bambu_geometry_import() {
    compare_flag_summary(
        "info-three-mf-prusa-nonempty",
        "--info",
        "prusa-nonempty.3mf",
        PRUSA_NONEMPTY,
    );
}

#[test]
fn cli_inspect_paint_grounds_non_bambu_geometry_import() {
    compare_flag_summary(
        "inspect-paint-three-mf-prusa-nonempty",
        "--inspect-paint",
        "prusa-nonempty.3mf",
        PRUSA_NONEMPTY,
    );
}

#[test]
fn cli_inspect_mesh_arranges_non_bambu_saved_project_like_native() {
    compare_summary("fa-n2sup", "fa-n2sup.3mf", FA_N2SUP, 2, None);
}

fn compare_flag_summary(name: &str, flag: &str, filename: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let input_path = root.join(filename);
    fs::write(&input_path, input).unwrap();
    let args = [flag.into(), input_path.into()];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(
        ares.stdout, native.stdout,
        "{flag} stdout differs: {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{flag} stderr differs: {root:?}"
    );
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{flag} files differ: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "{flag} result.json differs: {root:?}"
    );
}

fn compare_saved_project_upward_result(flag_name: &str, flag: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(flag_name);
    let input_path = root.join("two-object.3mf");
    fs::write(&input_path, input).unwrap();
    let args = [flag.into(), input_path.into()];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}

#[test]
fn cli_inspect_mesh_reports_three_stl_inputs() {
    compare_multi_summary(
        "three-stl-inputs",
        &[
            ("cube10.stl", CUBE10),
            ("cube08.stl", CUBE08),
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
        ],
        &["irregular-tetrahedron.stl", "cube10.stl", "cube08.stl"],
    );
}

fn compare_multi_summary(name: &str, inputs: &[(&str, &[u8])], object_names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let mut args: Vec<OsString> = vec!["--inspect-mesh".into()];
    for (filename, input) in inputs {
        let input_path = root.join(filename);
        fs::write(&input_path, input).unwrap();
        args.push(input_path.into_os_string());
    }
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    assert_multi_summary(&native.stdout, inputs, object_names, &root);
    assert_eq!(native.stderr, b"", "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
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

fn assert_multi_summary(
    stdout: &[u8],
    inputs: &[(&str, &[u8])],
    object_names: &[&str],
    root: &Path,
) {
    assert!(stdout.ends_with(b"\n"), "{root:?}");
    let summary: Value = serde_json::from_slice(stdout).unwrap();
    let sources = summary["sources"].as_array().unwrap();
    assert_eq!(sources.len(), inputs.len(), "{root:?}");
    for (source, (filename, _)) in sources.iter().zip(inputs) {
        assert!(source.as_str().unwrap().ends_with(filename), "{root:?}");
    }
    let objects = summary["objects"].as_array().unwrap();
    assert_eq!(objects.len(), object_names.len(), "{root:?}");
    for (object, name) in objects.iter().zip(object_names) {
        assert_eq!(object["name"], *name, "{root:?}");
        assert!(object["instance_count"].as_u64().unwrap() > 0, "{root:?}");
        assert_box(&object["bbox_object"], root);
        assert_box(&object["bbox_world"], root);
    }
}

fn compare_summary(
    name: &str,
    filename: &str,
    input: &[u8],
    object_count: usize,
    first_triangle_count: Option<u64>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let input_path = root.join(filename);
    fs::write(&input_path, input).unwrap();
    let args = [
        "--inspect-mesh".into(),
        "--logfile".into(),
        "../run.log".into(),
        input_path.into(),
    ];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    assert_summary(
        &native.stdout,
        filename,
        object_count,
        first_triangle_count,
        &root,
    );
    assert_eq!(native.stderr, b"", "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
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

fn compare_rejection(
    name: &str,
    input: &[u8],
    filename: &str,
    args: &[&str],
    expected_stderr: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let input_path = root.join(filename);
    if !input.is_empty() {
        fs::write(&input_path, input).unwrap();
    }
    let mut argv = args
        .iter()
        .map(|arg| OsString::from(*arg))
        .collect::<Vec<OsString>>();
    if !input.is_empty() {
        argv.push(input_path.to_string_lossy().into_owned().into());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);

    assert_eq!(native.status.code(), Some(254), "{root:?}");
    assert_eq!(native.stderr, expected_stderr.as_bytes(), "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("native/cwd/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -2, "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        ["out/", "result.json"],
        "{root:?}"
    );
}

fn assert_summary(
    stdout: &[u8],
    filename: &str,
    object_count: usize,
    first_triangle_count: Option<u64>,
    root: &Path,
) {
    assert!(stdout.ends_with(b"\n"), "{root:?}");
    let summary: Value = serde_json::from_slice(stdout).unwrap();
    assert_eq!(summary["sources"].as_array().unwrap().len(), 1, "{root:?}");
    assert!(
        summary["sources"][0].as_str().unwrap().ends_with(filename),
        "{root:?}"
    );
    let objects = summary["objects"].as_array().unwrap();
    assert_eq!(objects.len(), object_count, "{root:?}");
    for (index, object) in objects.iter().enumerate() {
        assert!(object["name"].is_string(), "{root:?}");
        assert!(object["triangle_count"].is_u64(), "{root:?}");
        assert!(object["instance_count"].is_u64(), "{root:?}");
        assert_box(&object["bbox_object"], root);
        if object["instance_count"].as_u64().unwrap() > 0 {
            assert_box(&object["bbox_world"], root);
            assert!(object["instance_offset"].is_array(), "{root:?}");
            assert!(object["plane_count"].is_u64(), "{root:?}");
            assert!(object["planes"].is_array(), "{root:?}");
        }
        if index == 0
            && let Some(count) = first_triangle_count
        {
            assert_eq!(object["triangle_count"], count, "{root:?}");
        }
    }
}

fn assert_box(value: &Value, root: &Path) {
    for key in ["min", "max", "size"] {
        assert_eq!(value[key].as_array().unwrap().len(), 3, "{root:?}");
    }
}

fn root(name: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("cli-inspect-mesh-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

#[test]
fn cli_inspect_mesh_rotated_float_exponent_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("rotated-exponent");
    let input_path = root.join("two-object.3mf");
    fs::write(&input_path, TWO_OBJECT_PROJECT).unwrap();
    let args = [
        "--inspect-mesh".into(),
        "--rotate-y".into(),
        "10".into(),
        "--allow-newer-file".into(),
        input_path.into(),
    ];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}
