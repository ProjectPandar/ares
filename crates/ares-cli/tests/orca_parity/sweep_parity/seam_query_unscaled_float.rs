use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn write_triangle(out: &mut Vec<u8>, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let n = if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 0.0, 0.0]
    };
    for v in [n, a, b, c] {
        for coord in v {
            out.extend_from_slice(&coord.to_le_bytes());
        }
    }
    out.extend_from_slice(&0_u16.to_le_bytes());
}

fn push_quad(out: &mut Vec<u8>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
    write_triangle(out, a, b, c);
    write_triangle(out, a, c, d);
}

/// Plate with two symmetric hexagonal holes centered around `x = -19.070014` so
/// the equilateral inner-wall triangle between them has an equidistant apex
/// where `unscaled<float>` (`x as f32 * 1e-6_f32`) differs by 1 ULP from
/// `(x as f64 * 1e-6) as f32` (`SeamPlacer.cpp:2356`).
fn build_symmetric_hex_plate_stl() -> Vec<u8> {
    let mut tris = Vec::new();
    let z0 = 0.0_f32;
    let z1 = 0.6_f32;
    let y0 = -4.9_f32;
    let y1 = 4.9_f32;
    let x_mid = -19.070_014_f64;
    let x_left = -28.0_f64;
    let x_right_hole_tile = -9.0_f64;
    let x_right = 28.0_f64;
    let hex_r = 3.55_f64;

    // Two tiled regions with hexagonal holes plus one solid balancing tile.
    let tiles = [
        (x_left, x_mid, x_mid - 4.465),
        (x_mid, x_right_hole_tile, x_mid + 4.465),
    ];
    for &(tx0, tx1, cx) in &tiles {
        let hex: [[f32; 2]; 6] = std::array::from_fn(|k| {
            let angle = (k as f64) * std::f64::consts::FRAC_PI_3;
            [
                (cx + hex_r * angle.cos()) as f32,
                (hex_r * angle.sin()) as f32,
            ]
        });
        let corners = [
            [tx1 as f32, y0],
            [tx1 as f32, y1],
            [tx0 as f32, y1],
            [tx0 as f32, y0],
        ];
        // Map each corner to its adjacent hex vertices (CCW outer, CW hole).
        // Hex vertices: 0=(+R,0), 1=(+R/2,+h), 2=(-R/2,+h), 3=(-R,0), 4=(-R/2,-h), 5=(+R/2,-h)
        let top_cap = |a: [f32; 2], b: [f32; 2], c: [f32; 2], tris: &mut Vec<u8>| {
            write_triangle(tris, [a[0], a[1], z1], [b[0], b[1], z1], [c[0], c[1], z1]);
            write_triangle(tris, [a[0], a[1], z0], [c[0], c[1], z0], [b[0], b[1], z0]);
        };
        // Right edge: corners[0]->corners[1] faces hex[5], hex[0], hex[1]
        top_cap(corners[0], corners[1], hex[0], &mut tris);
        top_cap(corners[1], hex[1], hex[0], &mut tris);
        top_cap(corners[0], hex[0], hex[5], &mut tris);
        // Top edge: corners[1]->corners[2] faces hex[1], hex[2]
        top_cap(corners[1], corners[2], hex[1], &mut tris);
        top_cap(corners[2], hex[2], hex[1], &mut tris);
        // Left edge: corners[2]->corners[3] faces hex[2], hex[3], hex[4]
        top_cap(corners[2], corners[3], hex[3], &mut tris);
        top_cap(corners[2], hex[3], hex[2], &mut tris);
        top_cap(corners[3], hex[4], hex[3], &mut tris);
        // Bottom edge: corners[3]->corners[0] faces hex[4], hex[5]
        top_cap(corners[3], corners[0], hex[4], &mut tris);
        top_cap(corners[0], hex[5], hex[4], &mut tris);

        // Hole inner walls (normals point inward toward hole center).
        for k in 0..6 {
            let p = hex[k];
            let q = hex[(k + 1) % 6];
            push_quad(
                &mut tris,
                [p[0], p[1], z0],
                [p[0], p[1], z1],
                [q[0], q[1], z1],
                [q[0], q[1], z0],
            );
        }
    }

    // Solid right balancing tile: [x_right_hole_tile, x_right] x [y0, y1]
    let rx0 = x_right_hole_tile as f32;
    let rx1 = x_right as f32;
    push_quad(
        &mut tris,
        [rx0, y0, z1],
        [rx1, y0, z1],
        [rx1, y1, z1],
        [rx0, y1, z1],
    );
    push_quad(
        &mut tris,
        [rx0, y0, z0],
        [rx0, y1, z0],
        [rx1, y1, z0],
        [rx1, y0, z0],
    );

    // Outer perimeter vertical walls of the full plate [x_left, x_right] x [y0, y1]
    let xl = x_left as f32;
    let xm = x_mid as f32;
    for &(ax, bx) in &[(xl, xm), (xm, rx0), (rx0, rx1)] {
        // Bottom outer wall y = y0 (normal -Y)
        push_quad(
            &mut tris,
            [ax, y0, z0],
            [bx, y0, z0],
            [bx, y0, z1],
            [ax, y0, z1],
        );
        // Top outer wall y = y1 (normal +Y)
        push_quad(
            &mut tris,
            [bx, y1, z0],
            [ax, y1, z0],
            [ax, y1, z1],
            [bx, y1, z1],
        );
    }
    // Left outer wall x = x_left (normal -X)
    push_quad(
        &mut tris,
        [xl, y1, z0],
        [xl, y0, z0],
        [xl, y0, z1],
        [xl, y1, z1],
    );
    // Right outer wall x = x_right (normal +X)
    push_quad(
        &mut tris,
        [rx1, y0, z0],
        [rx1, y1, z0],
        [rx1, y1, z1],
        [rx1, y0, z1],
    );

    let tri_count = (tris.len() / 50) as u32;
    let mut stl = Vec::with_capacity(84 + tris.len());
    stl.extend_from_slice(&[0_u8; 80]);
    stl.extend_from_slice(&tri_count.to_le_bytes());
    stl.extend_from_slice(&tris);
    stl
}

#[test]
fn seam_query_uses_single_precision_unscaled_float() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-seam-unscaled-float-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Neptune 3 Max 1.0 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["wall_loops"] = json!("2");
    process["outer_wall_line_width"] = json!("1.0");
    process["inner_wall_line_width"] = json!("1.0");
    process["seam_position"] = json!("aligned");
    process["sparse_infill_density"] = json!("0%");
    process["top_shell_layers"] = json!("0");
    process["bottom_shell_layers"] = json!("0");
    process["skirt_loops"] = json!("0");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("symmetric_hex_plate.stl");
    fs::write(&model, build_symmetric_hex_plate_stl()).unwrap();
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
