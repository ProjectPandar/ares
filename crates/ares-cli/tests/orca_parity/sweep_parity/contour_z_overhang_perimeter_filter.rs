use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn write_triangle(buf: &mut Vec<u8>, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
    buf.extend_from_slice(&[0_u8; 12]);
    for v in [a, b, c] {
        // 180-degree Z rotation puts the overhanging corner at +X/+Y where the
        // outer perimeter loop starts, while the shallow sloped roof sits on -X.
        for coord in [-v[0], -v[1], v[2]] {
            buf.extend_from_slice(&coord.to_le_bytes());
        }
    }
    buf.extend_from_slice(&0_u16.to_le_bytes());
}

fn push_quad(buf: &mut Vec<u8>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
    write_triangle(buf, a, b, c);
    write_triangle(buf, a, c, d);
}

/// Base `[0..12] x [0..12] x [0..2]` topped by an overhanging block with a
/// shallow `+X` sloped roof (`[-4..12] x [-4..12]` at `z = 2.0` tapering to
/// `[-4..4] x [-4..12]` at `z = 2.6`). At `z = 2.2`, the single outer wall
/// loop starts on the overhanging `-X/-Y` side (`OverhangPerimeter`) and wraps
/// onto the shallow sloped `+X` edge (`ExternalPerimeter`), so collection role
/// evaluates to `OverhangPerimeter` and `ContourZ` must skip the whole loop.
fn build_overhang_sloped_roof_stl() -> Vec<u8> {
    let mut tris = Vec::new();
    let (bx0, bx1, by0, by1) = (0.0_f32, 12.0_f32, 0.0_f32, 12.0_f32);
    let (ux0, uy0, ux1_top) = (-4.0_f32, -4.0_f32, 4.0_f32);
    let (z0, z1, z2) = (0.0_f32, 2.0_f32, 2.6_f32);
    // Base bottom (z = 0)
    push_quad(
        &mut tris,
        [bx0, by0, z0],
        [bx0, by1, z0],
        [bx1, by1, z0],
        [bx1, by0, z0],
    );
    // Base sides (z = 0..2)
    push_quad(
        &mut tris,
        [bx0, by0, z0],
        [bx1, by0, z0],
        [bx1, by0, z1],
        [bx0, by0, z1],
    );
    push_quad(
        &mut tris,
        [bx1, by0, z0],
        [bx1, by1, z0],
        [bx1, by1, z1],
        [bx1, by0, z1],
    );
    push_quad(
        &mut tris,
        [bx1, by1, z0],
        [bx0, by1, z0],
        [bx0, by1, z1],
        [bx1, by1, z1],
    );
    push_quad(
        &mut tris,
        [bx0, by1, z0],
        [bx0, by0, z0],
        [bx0, by0, z1],
        [bx0, by1, z1],
    );
    // Overhang underside (z = 2, L-shape around base: x in [-4, 0] and y in [-4, 0])
    push_quad(
        &mut tris,
        [ux0, uy0, z1],
        [ux0, by1, z1],
        [bx0, by1, z1],
        [bx0, uy0, z1],
    );
    push_quad(
        &mut tris,
        [bx0, uy0, z1],
        [bx0, by0, z1],
        [bx1, by0, z1],
        [bx1, uy0, z1],
    );
    // Upper top (z = 2.6, [-4..4] x [-4..12])
    push_quad(
        &mut tris,
        [ux0, uy0, z2],
        [ux1_top, uy0, z2],
        [ux1_top, by1, z2],
        [ux0, by1, z2],
    );
    // Upper sides (z = 2.0..2.6)
    push_quad(
        &mut tris,
        [ux0, uy0, z1],
        [bx1, uy0, z1],
        [ux1_top, uy0, z2],
        [ux0, uy0, z2],
    );
    push_quad(
        &mut tris,
        [bx1, uy0, z1],
        [bx1, by1, z1],
        [ux1_top, by1, z2],
        [ux1_top, uy0, z2],
    );
    push_quad(
        &mut tris,
        [bx1, by1, z1],
        [ux0, by1, z1],
        [ux0, by1, z2],
        [ux1_top, by1, z2],
    );
    push_quad(
        &mut tris,
        [ux0, by1, z1],
        [ux0, uy0, z1],
        [ux0, uy0, z2],
        [ux0, by1, z2],
    );

    let tri_count = (tris.len() / 50) as u32;
    let mut stl = Vec::with_capacity(84 + tris.len());
    stl.extend_from_slice(&[0_u8; 80]);
    stl.extend_from_slice(&tri_count.to_le_bytes());
    stl.extend_from_slice(&tris);
    stl
}

#[test]
fn contour_z_skips_ineligible_fill_and_overhang_perimeter_roles() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-contour-z-role-filter-");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 V2 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["zaa_enabled"] = json!("1");
    process["zaa_min_z"] = json!("0.1");
    process["detect_overhang_wall"] = json!("1");
    process["wall_loops"] = json!("1");
    process["sparse_infill_density"] = json!("0%");
    process["top_shell_layers"] = json!("2");
    process["bottom_shell_layers"] = json!("2");
    process["skirt_loops"] = json!("0");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("overhang_sloped_roof.stl");
    fs::write(&model, build_overhang_sloped_roof_stl()).unwrap();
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
