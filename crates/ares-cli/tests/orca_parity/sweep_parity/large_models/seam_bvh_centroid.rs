use std::{f64::consts::TAU, ffi::OsString, fs};

use serde_json::{Value, json};

use super::super::{compare_slice, temp_root};
use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn push_triangle(bytes: &mut Vec<u8>, vertices: [[f32; 3]; 3]) {
    bytes.extend([0; 12]);
    for vertex in vertices {
        bytes.extend(vertex.iter().flat_map(|coord| coord.to_le_bytes()));
    }
    bytes.extend([0; 2]);
}

/// A 66-triangle, 1 mm-tall cylinder paired with two coplanar opposite-facing
/// triangles at X coordinates (0.60, 1.55, 3.87). Their opposite vertex sum
/// orders differ by 1 ULP in f32: dividing by 3.0 separates their centroids and
/// puts the occluded face first in the BVH, while multiplying by 1.0/3.0 keeps
/// the centroids tied and preserves the visible face's rank.
fn cylinder_with_coplanar_baffle_stl() -> Vec<u8> {
    const SEGMENTS: usize = 16;
    const RADIUS: f64 = 4.0;
    const HEIGHT: f32 = 1.0;

    let mut bytes = vec![0; 80];
    bytes.extend(((SEGMENTS * 4 + 2) as u32).to_le_bytes());
    for i in 0..SEGMENTS {
        let a0 = TAU * i as f64 / SEGMENTS as f64;
        let a1 = TAU * (i + 1) as f64 / SEGMENTS as f64;
        let p0 = [(RADIUS * a0.cos()) as f32, (RADIUS * a0.sin()) as f32, 0.0];
        let p1 = [(RADIUS * a1.cos()) as f32, (RADIUS * a1.sin()) as f32, 0.0];
        let q0 = [p0[0], p0[1], HEIGHT];
        let q1 = [p1[0], p1[1], HEIGHT];
        push_triangle(&mut bytes, [p0, p1, q1]);
        push_triangle(&mut bytes, [p0, q1, q0]);
        push_triangle(&mut bytes, [[0.0, 0.0, 0.0], p1, p0]);
        push_triangle(&mut bytes, [[0.0, 0.0, HEIGHT], q0, q1]);
    }
    let v0 = [0.60_f32, 4.1_f32, 0.0_f32];
    let v1 = [1.55_f32, 4.1_f32, HEIGHT];
    let v2 = [3.87_f32, 4.1_f32, 0.0_f32];
    push_triangle(&mut bytes, [v0, v1, v2]);
    push_triangle(&mut bytes, [v0, v2, v1]);
    bytes
}

#[test]
fn aligned_seam_breaks_coplanar_ray_tie_by_reciprocal_centroid_rank() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-large-seam-bvh-centroid-");
    let presets = preset_files(&root, "Prusa", "Prusa MK4 0.4 nozzle");
    let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["seam_position"] = json!("aligned");
    let process_path = root.join("changed-process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("coplanar_baffle.stl");
    fs::write(&model, cylinder_with_coplanar_baffle_stl()).unwrap();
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
