//! The assembled instance takes its label from the global `ObjectID` counter
//! (`OrcaSlicer.cpp:4038-4056,4922-4936`, `Model.hpp:1437-1442`).

use std::{fs, path::Path};

use serde_json::json;

use super::{ares, case, fixture, native, presets, success};
use crate::{
    golden,
    runner::{OrcaRunner, repo_root},
};

fn compare(root: &Path, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = presets(root, "BBL", "Bambu Lab A1 0.4 nozzle");
    let args = [
        &["--load-settings", &settings, "--load-filaments", &filament],
        args,
    ]
    .concat();
    success(native(&runner, root, &args), root);
    success(ares(root, "ares.gcode", &args), root);
    let read = |path: &str| fs::read(root.join(path)).unwrap();
    golden::compare_ordered_bytes_generator_only(
        &read("native/plate_1.gcode"),
        &read("ares.gcode"),
    )
    .unwrap_or_else(|difference| panic!("G-code differs at {}: {difference}", root.display()));
}

const PARTS: [(&str, f32, f32); 5] = [
    ("a.stl", 60.0, 70.0),
    ("b.stl", 75.0, 70.0),
    ("c.stl", 90.0, 70.0),
    ("d.stl", 60.0, 90.0),
    ("e.stl", 75.0, 90.0),
];

/// Loading reallocates the model list, so the copies depend on the number of inputs.
#[test]
fn assembled_stl_label_matches_native_for_every_input_count() {
    for count in 1..=PARTS.len() {
        let root = case("label-stl");
        let mut args = vec!["--assemble", "--arrange", "0"];
        for (name, x, y) in &PARTS[..count] {
            fs::write(root.join(name), fixture::stl(*x, *y)).unwrap();
            args.push(name);
        }
        compare(&root, &args);
    }
}

#[test]
fn assembled_project_label_matches_native() {
    let root = case("label-project");
    fixture::project(&root.join("parts.3mf"));
    compare(&root, &["--assemble", "--arrange", "0", "parts.3mf"]);
}

#[test]
fn assemble_list_labels_match_native() {
    let root = case("label-list");
    fs::write(root.join("a.stl"), fixture::stl(0.0, 0.0)).unwrap();
    fs::copy(
        repo_root().join("tests/parity/two-loaded-filament-arrange/pyramid.obj"),
        root.join("b.obj"),
    )
    .unwrap();
    let list = json!({"plates": [{
        "plate_name": "labels",
        "need_arrange": false,
        "objects": [
            {"path": "a.stl", "count": 3, "filaments": [1], "assemble_index": [2, 0, 2],
             "pos_x": [60.0, 20.0, 40.0], "pos_y": [60.0, 0.0, 0.0], "pos_z": [0.0, 0.0, 0.0]},
            {"path": "a.stl", "count": 1, "filaments": [1], "pos_x": [60.0], "pos_y": [100.0]},
            {"path": "b.obj", "count": 2, "filaments": [1],
             "pos_x": [100.0, 40.0], "pos_y": [140.0, 0.0], "pos_z": [0.0, 0.0]},
        ],
    }]});
    fs::write(root.join("list.json"), list.to_string()).unwrap();
    compare(&root, &["--load-assemble-list", "list.json"]);
}
