//! `PrintObject.cpp:998-1002`, `GCode.cpp:2400-2401`: with nothing in the
//! object's first slice the support generator adds no raft either, so the raft
//! setting leaves the empty-first-layer refusal unchanged.

use std::fs;

use super::{OrcaRunner, stock::*};

/// An upside-down frustum on a 1.2 mm foot, which -0.7 mm of XY compensation
/// removes from the first layer only.
fn frustum() -> String {
    let corner = |index: usize| {
        let half = if index < 4 { 0.6 } else { 10.0 };
        let [x, y] = [[-half, -half], [half, -half], [half, half], [-half, half]][index % 4];
        format!("vertex {x} {y} {}\n", if index < 4 { 0 } else { 10 })
    };
    [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ]
    .iter()
    .fold("solid frustum\n".to_owned(), |stl, face| {
        let vertices = face.map(corner).concat();
        stl + "facet normal 0 0 0\nouter loop\n" + &vertices + "endloop\nendfacet\n"
    }) + "endsolid frustum\n"
}

const FIRST_LAYER: &str = "One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.\n";

fn compare(siblings: &[&str], options: &[&str]) {
    for raft_layers in ["0", "1", "3"] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let model = runner.work_dir().join("frustum.stl");
        fs::write(&model, frustum()).unwrap();
        let mut models = vec![model.to_str().unwrap()];
        models.extend(siblings);
        let mut args = vec![
            "--xy-contour-compensation",
            "-0.7",
            "--raft-layers",
            raft_layers,
        ];
        args.extend(options);
        let native = compare_refusal(&runner, &slice_args(MK4, &models, &args), -100);
        assert!(
            String::from_utf8_lossy(&native.stderr).ends_with(FIRST_LAYER),
            "raft_layers={raft_layers} at {:?}: {native:?}",
            runner.work_dir()
        );
    }
}

#[test]
fn normal_raft_keeps_the_empty_first_layer_error() {
    compare(&[], &["--support-type", "normal(auto)"]);
}

#[test]
fn organic_raft_keeps_the_empty_first_layer_error() {
    compare(
        &[],
        &["--support-type", "tree(auto)", "--support-style", "organic"],
    );
}

#[test]
fn printable_sibling_keeps_the_empty_first_layer_error() {
    compare(&["cube10.stl"], &["--support-type", "normal(auto)"]);
}
