use std::{ffi::OsString, path::Path};

use super::super::super::cli_no_check::run;
use super::super::{
    box_mesh, compare_resaved, joined_mesh, l_prism, materialize, mesh_fixture, resaved_by_native,
};
use super::inverted_box;
use crate::{artifacts, runner::OrcaRunner};

type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

fn crossing_outward_boxes() -> Mesh {
    joined_mesh(vec![
        box_mesh([0.0, 0.0, -5.0], [10.0, 10.0, 5.0]),
        box_mesh([5.0, 5.0, 0.0], [15.0, 15.0, 10.0]),
    ])
}

fn crossing_inverted_box() -> Mesh {
    joined_mesh(vec![
        box_mesh([0.0, 0.0, -5.0], [10.0, 10.0, 5.0]),
        inverted_box([5.0, 5.0, 0.0], [15.0, 15.0, 10.0]),
    ])
}

fn crossing_enclosed_box() -> Mesh {
    joined_mesh(vec![
        box_mesh([0.0, 0.0, -5.0], [10.0, 10.0, 5.0]),
        box_mesh([5.0, 5.0, 0.0], [15.0, 15.0, 10.0]),
        box_mesh([1.0, 1.0, -4.0], [2.0, 2.0, -3.0]),
    ])
}

fn nested_nonconvex_outside_box() -> Mesh {
    joined_mesh(vec![
        l_prism(),
        box_mesh([1.0, 1.0, -4.0], [2.0, 2.0, -3.0]),
    ])
}

/// Boxes that touch along edges. The second one misses a triangle.
fn touching_boxes_with_one_open() -> Mesh {
    let cube = |corner: [f32; 3]| box_mesh(corner, corner.map(|x| x + 10.0));
    let mut open = cube([0.0, 10.0, -5.0]);
    open.1.retain(|face| *face != [1, 2, 6]);
    joined_mesh(vec![
        cube([0.0, 0.0, 5.0]),
        open,
        cube([10.0, 0.0, -5.0]),
        cube([10.0, 10.0, -5.0]),
    ])
}

#[test]
fn cli_repair_touching_boxes_with_one_open_matches_native() {
    compare_resaved("touching-boxes.3mf", touching_boxes_with_one_open());
}

#[test]
fn cli_repair_crossing_outward_shells_matches_native() {
    compare_resaved("crossing-outward.3mf", crossing_outward_boxes());
}

#[test]
fn cli_repair_crossing_inverted_shell_reversed_matches_native() {
    compare_resaved("crossing-inverted.3mf", crossing_inverted_box());
}

#[test]
fn cli_repair_crossing_enclosing_shell_removed_matches_native() {
    compare_resaved("crossing-enclosing.3mf", crossing_enclosed_box());
}

#[test]
fn cli_repair_nested_nonconvex_outside_box_matches_native() {
    compare_resaved(
        "nested-nonconvex-outside.3mf",
        nested_nonconvex_outside_box(),
    );
}

#[test]
fn cli_repair_export_3mf_crossing_outward_mesh_matches_native() {
    compare_repaired_export_3mf("crossing-outward.3mf", crossing_outward_boxes());
}

#[test]
fn cli_repair_export_3mf_crossing_inverted_mesh_matches_native() {
    compare_repaired_export_3mf("crossing-inverted.3mf", crossing_inverted_box());
}

#[test]
fn cli_repair_export_3mf_crossing_enclosing_mesh_matches_native() {
    compare_repaired_export_3mf("crossing-enclosing.3mf", crossing_enclosed_box());
}

fn compare_repaired_export_3mf(name: &str, mesh: Mesh) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-export3mf-crossing-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = materialize(name, &mesh_fixture(mesh));
    let resaved = resaved_by_native(&runner, &root, &fixture);
    let expected = repaired_exported_mesh(runner.bin(), &root, "native", &resaved);
    let actual = repaired_exported_mesh(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &resaved,
    );
    assert_eq!(actual, expected, "{root:?}");
}

fn repaired_exported_mesh(bin: &Path, root: &Path, engine: &str, input: &Path) -> Mesh {
    let out = root.join(format!("{engine}-repaired.3mf"));
    let argv: Vec<OsString> = vec![
        "--export-3mf".into(),
        out.as_os_str().to_owned(),
        "--repair".into(),
        input.as_os_str().to_owned(),
    ];
    let result = run(bin, root, engine, &argv);
    assert_eq!(result.status.code(), Some(0), "{root:?}");
    super::super::meshes::read_mesh(&out)
}
