use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

fn write_box_stl(path: &Path, w: f32, d: f32, h: f32) {
    let v = [
        [0.0, 0.0, 0.0],
        [w, 0.0, 0.0],
        [w, d, 0.0],
        [0.0, d, 0.0],
        [0.0, 0.0, h],
        [w, 0.0, h],
        [w, d, h],
        [0.0, d, h],
    ];
    let faces = [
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
    ];
    let mut bytes = Vec::with_capacity(84 + faces.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(faces.len() as u32).to_le_bytes());
    for [a, b, c] in faces {
        bytes.extend_from_slice(&[0u8; 12]);
        for vertex in [v[a], v[b], v[c]] {
            for coord in vertex {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn run_flavor(flavor: &str, prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(prefix);
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");

    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("machine.json")).unwrap()).unwrap();
    machine["gcode_flavor"] = json!(flavor);
    machine["use_relative_e_distances"] = json!("0");
    machine["before_layer_change_gcode"] = json!(";BEFORE_LAYER_CHANGE\n;[layer_z]");
    machine["retraction_minimum_travel"] = json!(["20"]);
    let machine_path = root.join("machine.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();

    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["exclude_object"] = json!("1");
    process["brim_type"] = json!("outer_only");
    process["brim_width"] = json!("2");
    process["brim_object_gap"] = json!("0.1");
    process["skirt_loops"] = json!("0");
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    // Outer brim ends within `retraction_minimum_travel` of the object's first
    // extrusion, leaving `e_position > 0` when the object-start label flushes.
    // Upstream `GCodeWriter::add_object_start_labels` (`GCodeWriter.cpp:1630-1636`)
    // emits no `G92 E0` before the start label.
    let stl_path = root.join("box10.stl");
    write_box_stl(&stl_path, 10.0, 10.0, 0.4);

    let argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine_path.display(), process_path.display()).into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        stl_path.into_os_string(),
    ]
    .into();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn absolute_e_klipper_object_start_label_omits_spurious_reset_e() {
    run_flavor("klipper", "sweep-obj-start-e-klipper-");
}

#[test]
fn absolute_e_marlin2_object_start_label_omits_spurious_reset_e() {
    run_flavor("marlin2", "sweep-obj-start-e-marlin2-");
}
