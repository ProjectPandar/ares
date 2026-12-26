use super::{compare_slice, temp_root};

use std::{f32::consts::TAU, ffi::OsString, fs, path::Path};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

type Tri = [[f32; 3]; 3];

fn write_binary_stl(path: &Path, triangles: &[Tri]) {
    let mut bytes = Vec::with_capacity(84 + triangles.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for tri in triangles {
        bytes.extend_from_slice(&[0u8; 12]);
        for vertex in tri {
            for coord in vertex {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn push_ring_tube(
    tris: &mut Vec<Tri>,
    center: [f32; 2],
    z: [f32; 2],
    radii: [f32; 2],
    segments: usize,
) {
    let [cx, cy] = center;
    let [z0, z1] = z;
    let [r_in, r_out] = radii;
    let outer: Vec<[f32; 2]> = (0..segments)
        .map(|i| {
            let a = TAU * (i as f32) / (segments as f32);
            [cx + r_out * a.cos(), cy + r_out * a.sin()]
        })
        .collect();
    let inner: Vec<[f32; 2]> = (0..segments)
        .map(|i| {
            let a = TAU * (i as f32) / (segments as f32);
            [cx + r_in * a.cos(), cy + r_in * a.sin()]
        })
        .collect();
    for i in 0..segments {
        let j = (i + 1) % segments;
        let [ox0, oy0] = outer[i];
        let [ox1, oy1] = outer[j];
        let [ix0, iy0] = inner[i];
        let [ix1, iy1] = inner[j];
        tris.push([[ox0, oy0, z0], [ix0, iy0, z0], [ox1, oy1, z0]]);
        tris.push([[ox1, oy1, z0], [ix0, iy0, z0], [ix1, iy1, z0]]);
        tris.push([[ox0, oy0, z1], [ox1, oy1, z1], [ix0, iy0, z1]]);
        tris.push([[ox1, oy1, z1], [ix1, iy1, z1], [ix0, iy0, z1]]);
        tris.push([[ox0, oy0, z0], [ox1, oy1, z0], [ox1, oy1, z1]]);
        tris.push([[ox0, oy0, z0], [ox1, oy1, z1], [ox0, oy0, z1]]);
        tris.push([[ix0, iy0, z0], [ix1, iy1, z1], [ix1, iy1, z0]]);
        tris.push([[ix0, iy0, z0], [ix0, iy0, z1], [ix1, iy1, z1]]);
    }
}

fn push_box(tris: &mut Vec<Tri>, min: [f32; 3], max: [f32; 3]) {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let v = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    for [a, b, c] in [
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
    ] {
        tris.push([v[a], v[b], v[c]]);
    }
}

#[test]
fn external_avoid_crossing_routes_negative_local_hole_in_world_frame() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-acp-external-world-");
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["reduce_crossing_wall"] = json!("1");
    process["max_travel_detour_distance"] = json!("0");
    process["wall_generator"] = json!("classic");
    process["wall_loops"] = json!("1");
    process["outer_wall_line_width"] = json!("0.42");
    process["inner_wall_line_width"] = json!("0.50");
    process["line_width"] = json!("0.42");
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["initial_layer_line_width"] = json!("0.42");
    process["seam_position"] = json!("back");
    process["skirt_loops"] = json!("0");
    process["sparse_infill_density"] = json!("0%");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    // Place the circular hole in the negative local quadrant of the first
    // object so an external detour from the second object crosses it where
    // truncation toward zero differs between object-local and world frames
    // (`AvoidCrossingPerimeters.cpp:1257-1262, 1327-1328`).
    let mut holed_plate = Vec::new();
    push_ring_tube(&mut holed_plate, [0.0, 0.0], [0.0, 0.4], [2.2, 10.0], 40);
    push_ring_tube(&mut holed_plate, [22.0, 0.0], [0.0, 0.4], [1.5, 8.0], 32);
    push_box(&mut holed_plate, [-10.0, 14.0, 0.0], [10.0, 28.0, 0.4]);
    let holed_path = root.join("holed_plate.stl");
    write_binary_stl(&holed_path, &holed_plate);

    let mut wide_box = Vec::new();
    push_box(&mut wide_box, [0.0, 0.0, 0.0], [35.0, 12.0, 0.4]);
    let box_path = root.join("wide_box.stl");
    write_binary_stl(&box_path, &wide_box);

    let argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            fixture.join("machine.json").display(),
            process_path.display()
        )
        .into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        holed_path.into_os_string(),
        box_path.into_os_string(),
    ]
    .into();
    compare_slice(&runner, &root, &argv);
}
