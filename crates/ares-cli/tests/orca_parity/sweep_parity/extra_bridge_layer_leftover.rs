//! Parity for `enable_extra_bridge_layer` (`PrintObject.cpp:2284-2285, 2348, 4115-4266`).
//! A stepped roof produces a non-empty `leftover` solid surface next to the extra internal
//! bridge layer so the leftover safety-offset union, two-stage shrink-then-expand filter,
//! and surface ordering are exercised directly against Native.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

#[test]
fn extra_bridge_internal_only_leftover_matches_native() {
    check_mode("internal_bridge_only");
}

#[test]
fn extra_bridge_apply_to_all_leftover_matches_native() {
    check_mode("apply_to_all");
}

fn check_mode(mode: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-extra-bridge-{mode}-"));
    let presets = preset_files(&root, "Prusa", "Prusa MK4 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["wall_loops"] = json!("2");
    process["bottom_shell_layers"] = json!("3");
    process["top_shell_layers"] = json!("4");
    process["sparse_infill_density"] = json!("15%");
    process["sparse_infill_pattern"] = json!("crosshatch");
    process["internal_solid_infill_line_width"] = json!("120%");
    process["dont_filter_internal_bridges"] = json!("disabled");
    process["enable_extra_bridge_layer"] = json!(mode);
    let process_path = root.join("process-extra-bridge.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("stepped-bridge.stl");
    write_stepped_block_stl(&model, 3.0, 3.0, 3.2);
    let settings = format!("{};{}", presets[0], process_path.display());
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

fn write_stepped_block_stl(path: &Path, step_x: f32, low_z: f32, high_z: f32) {
    let profile = [
        (0.0_f32, 0.0_f32),
        (18.0, 0.0),
        (18.0, low_z),
        (step_x, low_z),
        (step_x, high_z),
        (0.0, high_z),
    ];
    let rects = [
        [(0.0, 0.0), (18.0, 0.0), (18.0, low_z), (0.0, low_z)],
        [
            (0.0, low_z),
            (step_x, low_z),
            (step_x, high_z),
            (0.0, high_z),
        ],
    ];
    let mut tris = Vec::with_capacity(20);
    for rect in rects {
        let front = rect.map(|(x, z)| [x, 0.0_f32, z]);
        push_quad(&mut tris, front[0], front[1], front[2], front[3]);
        let back = rect.map(|(x, z)| [x, 16.0_f32, z]);
        push_quad(&mut tris, back[0], back[3], back[2], back[1]);
    }
    for index in 0..profile.len() {
        let (x0, z0) = profile[index];
        let (x1, z1) = profile[(index + 1) % profile.len()];
        push_quad(
            &mut tris,
            [x0, 0.0, z0],
            [x0, 16.0, z0],
            [x1, 16.0, z1],
            [x1, 0.0, z1],
        );
    }
    let mut bytes = Vec::with_capacity(84 + tris.len() * 50);
    bytes.extend_from_slice(&[0_u8; 80]);
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for [a, b, c] in tris {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        for coord in [n[0] / len, n[1] / len, n[2] / len] {
            bytes.extend_from_slice(&coord.to_le_bytes());
        }
        for vertex in [a, b, c] {
            for coord in vertex {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn push_quad(tris: &mut Vec<[[f32; 3]; 3]>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
    tris.push([a, b, c]);
    tris.push([a, c, d]);
}
