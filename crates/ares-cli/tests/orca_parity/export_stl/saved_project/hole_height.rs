use std::fs;

use super::{super::repair_route::soup_stl, compare_export, unchanged::resave_stl};
use crate::OrcaRunner;

// Lower one roof corner close to the base without joining it to the base
// vertex. Both diagonals of the bent rim are available to the hole filler.
fn separated_roof() -> Vec<u8> {
    let vertices = [
        [-5., -5., 0.],
        [-5., 5., 0.],
        [5., 5., 0.],
        [5., -5., 0.],
        [-5., -5., 10.],
        [4.5, 4.5, 0.5],
        [-5., 5., 10.],
        [5., -5., 10.],
        [5., 5., 10.],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 5, 6],
        [4, 7, 5],
        [0, 3, 7],
        [0, 7, 4],
        [1, 6, 8],
        [1, 8, 2],
        [0, 4, 6],
        [0, 6, 1],
        [3, 2, 8],
        [3, 8, 7],
    ];
    soup_stl(&vertices, &faces)
}

fn compare_roof(args: &[&str], payload: &str, repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("roof.stl");
    fs::write(&source, separated_roof()).unwrap();
    resave_stl(&runner, &source);
    compare_export(&runner, args, payload, repair);
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_3mf() {
    compare_roof(&["--export-3mf", "model.3mf"], "out/model.3mf", true);
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_stl() {
    compare_roof(&["--export-stl"], "out/stl/obj_1_roof.stl", true);
}

#[test]
fn repair_uses_hole_height_for_bent_roof_in_stls() {
    compare_roof(
        &["--export-stls", "plurals"],
        "plurals/obj_1_roof.stl",
        true,
    );
}

#[test]
fn export_3mf_keeps_the_bent_roof_open_without_repair() {
    compare_roof(&["--export-3mf", "model.3mf"], "out/model.3mf", false);
}

#[test]
fn export_stl_keeps_the_bent_roof_open_without_repair() {
    compare_roof(&["--export-stl"], "out/stl/obj_1_roof.stl", false);
}

#[test]
fn export_stls_keeps_the_bent_roof_open_without_repair() {
    compare_roof(
        &["--export-stls", "plurals"],
        "plurals/obj_1_roof.stl",
        false,
    );
}
