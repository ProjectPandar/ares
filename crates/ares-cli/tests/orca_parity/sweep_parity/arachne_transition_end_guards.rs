use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use super::{compare_slice, temp_root};
use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn write_binary_stl(path: &Path, triangles: &[([f32; 3], [f32; 3], [f32; 3])]) {
    let mut bytes = vec![0_u8; 80];
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for &(a, b, c) in triangles {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let inv = if len > 0.0 { 1.0 / len } else { 1.0 };
        for value in [
            n[0] * inv,
            n[1] * inv,
            n[2] * inv,
            a[0],
            a[1],
            a[2],
            b[0],
            b[1],
            b[2],
            c[0],
            c[1],
            c[2],
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn push_quad(
    triangles: &mut Vec<([f32; 3], [f32; 3], [f32; 3])>,
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    d: [f32; 3],
) {
    triangles.push((a, b, c));
    triangles.push((a, c, d));
}

fn push_box(
    triangles: &mut Vec<([f32; 3], [f32; 3], [f32; 3])>,
    [x0, y0, z0]: [f32; 3],
    [x1, y1, z1]: [f32; 3],
) {
    push_quad(
        triangles,
        [x0, y0, z0],
        [x0, y1, z0],
        [x1, y1, z0],
        [x1, y0, z0],
    );
    push_quad(
        triangles,
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    );
    push_quad(
        triangles,
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y0, z1],
        [x0, y0, z1],
    );
    push_quad(
        triangles,
        [x1, y0, z0],
        [x1, y1, z0],
        [x1, y1, z1],
        [x1, y0, z1],
    );
    push_quad(
        triangles,
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y1, z1],
        [x1, y1, z1],
    );
    push_quad(
        triangles,
        [x0, y1, z0],
        [x0, y0, z0],
        [x0, y0, z1],
        [x0, y1, z1],
    );
}

fn build_labyrinth_grid_stl(path: &Path) {
    let mut triangles = Vec::new();
    let (z0, z1) = (0.0_f32, 2.4_f32);
    for i in 0..5_usize {
        let x0 = (i as f32) * 4.5;
        let wx = 0.35 + (i as f32) * 0.42;
        push_box(&mut triangles, [x0, 0.0, z0], [x0 + wx, 20.0, z1]);
        let y0 = (i as f32) * 4.5;
        let wy = 0.28 + ((4 - i) as f32) * 0.38;
        push_box(&mut triangles, [0.0, y0, z0], [20.0, y0 + wy, z1]);
    }
    for k in 0..3_usize {
        let off = (k as f32) * 5.0;
        let pts = [
            [off, 0.0_f32],
            [off + 0.3, 0.0],
            [off + 9.0, 18.0],
            [off + 6.8, 18.0],
        ];
        push_quad(
            &mut triangles,
            [pts[0][0], pts[0][1], z1],
            [pts[1][0], pts[1][1], z1],
            [pts[2][0], pts[2][1], z1],
            [pts[3][0], pts[3][1], z1],
        );
        push_quad(
            &mut triangles,
            [pts[0][0], pts[0][1], z0],
            [pts[3][0], pts[3][1], z0],
            [pts[2][0], pts[2][1], z0],
            [pts[1][0], pts[1][1], z0],
        );
        for idx in 0..4_usize {
            let p = pts[idx];
            let q = pts[(idx + 1) % 4];
            push_quad(
                &mut triangles,
                [p[0], p[1], z0],
                [q[0], q[1], z0],
                [q[0], q[1], z1],
                [p[0], p[1], z1],
            );
        }
    }
    write_binary_stl(path, &triangles);
}

fn run_labyrinth_case(label: &str, overrides: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-arachne-transition-end-{label}-"));
    let presets = preset_files(&root, "Prusa", "Prusa MK4S 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for &(key, value) in &[
        ("wall_generator", "arachne"),
        ("skirt_loops", "0"),
        ("brim_type", "no_brim"),
        ("sparse_infill_density", "15%"),
        ("enable_arc_fitting", "0"),
    ] {
        process[key] = json!(value);
    }
    for &(key, value) in overrides {
        process[key] = json!(value);
    }
    let process_path = root.join(format!("process-arachne-{label}.json"));
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("labyrinth_grid.stl");
    build_labyrinth_grid_stl(&model);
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

/// `SkeletalTrapezoidation::isGoingDown` (`SkeletalTrapezoidation.cpp:1221-1229`)
/// and `generateTransitionEnd` (`:1112-1132`) warn and return `false` in release builds
/// when traversing edges without a recorded transition midpoint or non-central edges.
#[test]
fn arachne_transition_end_high_length_matches_native() {
    run_labyrinth_case(
        "high",
        &[
            ("wall_loops", "6"),
            ("wall_distribution_count", "5"),
            ("wall_transition_angle", "59"),
            ("wall_transition_length", "200%"),
            ("wall_transition_filter_deviation", "5%"),
        ],
    );
}

#[test]
fn arachne_transition_end_zero_filter_matches_native() {
    run_labyrinth_case(
        "zero-filter",
        &[
            ("wall_loops", "4"),
            ("wall_distribution_count", "2"),
            ("wall_transition_angle", "45"),
            ("wall_transition_length", "300%"),
            ("wall_transition_filter_deviation", "0%"),
            ("min_bead_width", "100%"),
            ("min_feature_size", "50%"),
        ],
    );
}
