use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn write_triangle(buf: &mut Vec<u8>, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
    buf.extend_from_slice(&[0_u8; 12]);
    for v in [a, b, c] {
        for coord in v {
            buf.extend_from_slice(&coord.to_le_bytes());
        }
    }
    buf.extend_from_slice(&0_u16.to_le_bytes());
}

fn push_rotated_box(tris: &mut Vec<u8>, center: [f32; 2], size: [f32; 2], z: [f32; 2], deg: f32) {
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    let [hx, hy] = [size[0] * 0.5, size[1] * 0.5];
    let corners = [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
        .map(|[x, y]| [center[0] + x * c - y * s, center[1] + x * s + y * c]);
    let p = [
        [corners[0][0], corners[0][1], z[0]],
        [corners[1][0], corners[1][1], z[0]],
        [corners[2][0], corners[2][1], z[0]],
        [corners[3][0], corners[3][1], z[0]],
        [corners[0][0], corners[0][1], z[1]],
        [corners[1][0], corners[1][1], z[1]],
        [corners[2][0], corners[2][1], z[1]],
        [corners[3][0], corners[3][1], z[1]],
    ];
    for [a, b, c_idx, d] in [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [1, 2, 6, 5],
        [3, 0, 4, 7],
    ] {
        write_triangle(tris, p[a], p[b], p[c_idx]);
        write_triangle(tris, p[a], p[c_idx], p[d]);
    }
}

/// Small rotated islands sandwiched between two outer walls so `seam_gap`
/// clips each island's outer loop down to a single 2-point segment while
/// neighbouring walls stay within one nozzle diameter of the de-retraction hop.
fn build_clipped_islands_stl() -> Vec<u8> {
    let mut tris = Vec::new();
    push_rotated_box(&mut tris, [4.0, 4.0], [8.0, 10.0], [0.0, 0.6], 0.0);
    push_rotated_box(&mut tris, [12.9, 4.0], [8.0, 10.0], [0.0, 0.6], 0.0);
    for (k, (w, deg)) in [
        (0.72_f32, 13.0_f32),
        (0.73, 19.0),
        (0.74, 27.0),
        (0.75, 37.0),
        (0.76, 53.0),
        (0.74, 71.0),
    ]
    .into_iter()
    .enumerate()
    {
        push_rotated_box(
            &mut tris,
            [8.45, 1.0 + k as f32 * 1.1],
            [w, w],
            [0.0, 0.6],
            deg,
        );
    }
    let tri_count = (tris.len() / 50) as u32;
    let mut stl = Vec::with_capacity(84 + tris.len());
    stl.extend_from_slice(&[0_u8; 80]);
    stl.extend_from_slice(&tri_count.to_le_bytes());
    stl.extend_from_slice(&tris);
    stl
}

#[test]
fn wipe_before_external_reads_clipped_loop_endpoints() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-wipe-before-external-clipped-");
    let presets = preset_files(&root, "Prusa", "Prusa CORE One 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["wall_generator"] = json!("classic");
    process["wall_loops"] = json!("2");
    process["seam_gap"] = json!("1.05");
    process["wipe_before_external_loop"] = json!("1");
    process["enable_arc_fitting"] = json!("0");
    process["sparse_infill_density"] = json!("0%");
    process["top_shell_layers"] = json!("0");
    process["bottom_shell_layers"] = json!("0");
    process["skirt_loops"] = json!("0");
    process["brim_type"] = json!("no_brim");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("clipped_islands.stl");
    fs::write(&model, build_clipped_islands_stl()).unwrap();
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
