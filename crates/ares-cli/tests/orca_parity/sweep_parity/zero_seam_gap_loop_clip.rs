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

/// Square pyramids tapering through `slice_z = 0.9` with tip widths spanning the
/// perimeter inset threshold so a collapsed tip produces a zero-length
/// `ExtrusionLoop` after simplification.
fn build_needle_pyramids_stl() -> Vec<u8> {
    let mut tris = Vec::new();
    let tip_sides: [f32; 8] = [0.532, 0.533, 0.534, 0.535, 0.536, 0.538, 0.540, 0.542];
    for (idx, side) in tip_sides.into_iter().enumerate() {
        let ox = (idx % 4) as f32 * 10.0;
        let oy = (idx / 4) as f32 * 10.0;
        let h = 0.9 / (1.0 - side / 6.0);
        let p0 = [ox, oy, 0.0];
        let p1 = [ox + 6.0, oy, 0.0];
        let p2 = [ox + 6.0, oy + 6.0, 0.0];
        let p3 = [ox, oy + 6.0, 0.0];
        let apex = [ox + 3.0, oy + 3.0, h];
        write_triangle(&mut tris, p0, p3, p2);
        write_triangle(&mut tris, p0, p2, p1);
        write_triangle(&mut tris, p0, p1, apex);
        write_triangle(&mut tris, p1, p2, apex);
        write_triangle(&mut tris, p2, p3, apex);
        write_triangle(&mut tris, p3, p0, apex);
    }
    let tri_count = (tris.len() / 50) as u32;
    let mut stl = Vec::with_capacity(84 + tris.len());
    stl.extend_from_slice(&[0_u8; 80]);
    stl.extend_from_slice(&tri_count.to_le_bytes());
    stl.extend_from_slice(&tris);
    stl
}

#[test]
fn zero_seam_gap_preserves_zero_length_extrusion_loop() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-zero-seam-gap-loop-");
    let presets = preset_files(&root, "Meltingplot", "Meltingplot CHX 350 0.6 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["outer_wall_line_width"] = json!("0.6");
    process["seam_gap"] = json!("0");
    process["enable_arc_fitting"] = json!("0");
    process["wall_generator"] = json!("classic");
    process["wall_loops"] = json!("1");
    process["sparse_infill_density"] = json!("0%");
    process["top_shell_layers"] = json!("0");
    process["bottom_shell_layers"] = json!("0");
    process["skirt_loops"] = json!("0");
    process["brim_type"] = json!("no_brim");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("needle_pyramids.stl");
    fs::write(&model, build_needle_pyramids_stl()).unwrap();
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
