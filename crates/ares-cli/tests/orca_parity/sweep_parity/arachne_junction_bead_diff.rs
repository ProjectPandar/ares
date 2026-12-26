use std::{f64::consts::TAU, ffi::OsString, fs, path::Path};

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

fn build_gear13_stl(path: &Path) {
    let teeth = 13_usize;
    let pts_per_tooth = 4_usize;
    let count = teeth * pts_per_tooth;
    let mut outer = Vec::with_capacity(count);
    let mut inner = Vec::with_capacity(count);
    for k in 0..count {
        let mut ang = TAU * (k as f64) / (count as f64);
        let phase = k % pts_per_tooth;
        let r_out = if phase == 1 || phase == 2 { 14.0 } else { 9.6 };
        if phase == 1 {
            ang -= 0.04;
        } else if phase == 2 {
            ang += 0.04;
        }
        let r_in = 4.2 + 0.4 * (6.0 * ang).cos();
        outer.push([(r_out * ang.cos()) as f32, (r_out * ang.sin()) as f32]);
        inner.push([(r_in * ang.cos()) as f32, (r_in * ang.sin()) as f32]);
    }
    let mut triangles = Vec::new();
    let (z0, z1) = (0.0_f32, 2.4_f32);
    for i in 0..count {
        let j = (i + 1) % count;
        let (o0, o1) = (outer[i], outer[j]);
        let (i0, i1) = (inner[i], inner[j]);
        push_quad(
            &mut triangles,
            [o0[0], o0[1], z1],
            [o1[0], o1[1], z1],
            [i1[0], i1[1], z1],
            [i0[0], i0[1], z1],
        );
        push_quad(
            &mut triangles,
            [o0[0], o0[1], z0],
            [i0[0], i0[1], z0],
            [i1[0], i1[1], z0],
            [o1[0], o1[1], z0],
        );
        push_quad(
            &mut triangles,
            [o0[0], o0[1], z0],
            [o1[0], o1[1], z0],
            [o1[0], o1[1], z1],
            [o0[0], o0[1], z1],
        );
        push_quad(
            &mut triangles,
            [i1[0], i1[1], z0],
            [i0[0], i0[1], z0],
            [i0[0], i0[1], z1],
            [i1[0], i1[1], z1],
        );
    }
    write_binary_stl(path, &triangles);
}

/// `SkeletalTrapezoidation::connectJunctions` (`SkeletalTrapezoidation.cpp:2005-2041`)
/// and `generateJunctions` (`:1765-1769`) warn and continue in release builds when
/// paired quad sides differ by more than one bead.
#[test]
fn arachne_junction_unequal_bead_counts_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-arachne-junction-bead-diff-");
    let presets = preset_files(&root, "Prusa", "Prusa MK4S 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in [
        ("wall_generator", "arachne"),
        ("wall_loops", "6"),
        ("wall_distribution_count", "5"),
        ("wall_transition_angle", "59"),
        ("wall_transition_length", "200%"),
        ("wall_transition_filter_deviation", "5%"),
        ("skirt_loops", "0"),
        ("brim_type", "no_brim"),
        ("sparse_infill_density", "15%"),
        ("enable_arc_fitting", "0"),
    ] {
        process[key] = json!(value);
    }
    let process_path = root.join("process-arachne-junction.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("gear13.stl");
    build_gear13_stl(&model);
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
