use std::{ffi::OsString, fs};

use serde_json::{Value, json};

use super::super::{compare_slice, temp_root};
use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn append_box(bytes: &mut Vec<u8>, x: (f32, f32), y: (f32, f32), z: (f32, f32)) {
    let vertices = [
        [x.0, y.0, z.0],
        [x.1, y.0, z.0],
        [x.1, y.1, z.0],
        [x.0, y.1, z.0],
        [x.0, y.0, z.1],
        [x.1, y.0, z.1],
        [x.1, y.1, z.1],
        [x.0, y.1, z.1],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    for [a, b, c] in faces {
        bytes.extend([0; 12]);
        for vertex in [vertices[a], vertices[b], vertices[c]] {
            bytes.extend(vertex.iter().flat_map(|coord| coord.to_le_bytes()));
        }
        bytes.extend([0; 2]);
    }
}

/// A 72-triangle stepped cantilever with a 0.22 mm top slot at Z 16.8 mm.
/// Under strong tree supports, descending hole propagation attaches a hollow
/// trunk hole to the narrow floor strip; offsetting the strip inward leaves a
/// clockwise outer contour that must fail vertical-line validation.
fn stepped_cantilever_stl() -> Vec<u8> {
    let boxes = [
        ((-10.0, 0.0), (-10.0, 10.0), (0.0, 23.0)),
        ((0.0, 20.0), (-10.0, 10.0), (21.0, 23.0)),
        ((0.0, 20.0), (-10.0, 10.0), (0.0, 6.0)),
        ((0.0, 13.06), (-10.0, 10.0), (6.0, 16.8)),
        ((0.0, 5.337), (-10.0, 10.0), (16.8, 17.05)),
        ((5.557, 13.06), (-10.0, 10.0), (16.8, 17.05)),
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(((boxes.len() * 12) as u32).to_le_bytes());
    for (x, y, z) in boxes {
        append_box(&mut bytes, x, y, z);
    }
    bytes
}

#[test]
fn strong_tree_support_floor_aborts_invalid_vertical_line_fill() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-large-vertical-line-validation-");
    let presets = preset_files(&root, "Prusa", "Prusa MK4 0.4 nozzle");
    let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in [
        ("enable_support", "1"),
        ("support_type", "tree(auto)"),
        ("support_style", "tree_strong"),
        ("tree_support_branch_diameter", "8"),
    ] {
        process[key] = json!(value);
    }
    let process_path = root.join("changed-process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("stepped_cantilever.stl");
    fs::write(&model, stepped_cantilever_stl()).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", presets[0], process_path.to_str().unwrap()).into(),
        "--load-filaments".into(),
        OsString::from(&presets[2]),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
