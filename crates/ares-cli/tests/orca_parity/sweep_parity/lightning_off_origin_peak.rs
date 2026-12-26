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

fn build_sloped_dome_stl(path: &Path) {
    let n = 24_usize;
    let levels: [(f32, f64, f64, f64); 6] = [
        (0.0, 12.0, 11.0, 0.0),
        (1.6, 12.0, 11.0, 0.0),
        (3.4, 9.6, 8.2, 0.8),
        (5.2, 7.2, 5.8, 1.8),
        (6.8, 4.2, 3.4, 2.4),
        (8.0, 2.2, 1.8, 2.6),
    ];
    let rings: Vec<(f32, Vec<[f32; 2]>)> = levels
        .iter()
        .map(|&(z, rx, ry, xshift)| {
            let pts = (0..n)
                .map(|k| {
                    let ang = TAU * (k as f64) / (n as f64);
                    [(xshift + rx * ang.cos()) as f32, (ry * ang.sin()) as f32]
                })
                .collect();
            (z, pts)
        })
        .collect();
    let mut triangles = Vec::new();
    let (z0, ref r0) = rings[0];
    let cx0 = r0.iter().map(|p| p[0]).sum::<f32>() / (n as f32);
    let cy0 = r0.iter().map(|p| p[1]).sum::<f32>() / (n as f32);
    for i in 0..n {
        let p1 = r0[i];
        let p2 = r0[(i + 1) % n];
        triangles.push(([cx0, cy0, z0], [p2[0], p2[1], z0], [p1[0], p1[1], z0]));
    }
    for pair in rings.windows(2) {
        let (za, ref ra) = pair[0];
        let (zb, ref rb) = pair[1];
        for i in 0..n {
            let j = (i + 1) % n;
            let (a1, a2) = (ra[i], ra[j]);
            let (b1, b2) = (rb[i], rb[j]);
            triangles.push(([a1[0], a1[1], za], [a2[0], a2[1], za], [b2[0], b2[1], zb]));
            triangles.push(([a1[0], a1[1], za], [b2[0], b2[1], zb], [b1[0], b1[1], zb]));
        }
    }
    let (zn, ref rn) = *rings.last().unwrap();
    let cxn = rn.iter().map(|p| p[0]).sum::<f32>() / (n as f32);
    let cyn = rn.iter().map(|p| p[1]).sum::<f32>() / (n as f32);
    for i in 0..n {
        let p1 = rn[i];
        let p2 = rn[(i + 1) % n];
        triangles.push(([cxn, cyn, zn], [p1[0], p1[1], zn], [p2[0], p2[1], zn]));
    }
    write_binary_stl(path, &triangles);
}

fn run_sloped_dome_case(label: &str, density: &str, wall_generator: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-lightning-off-origin-{label}-"));
    let presets = preset_files(&root, "Prusa", "Prusa MK4S 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in [
        ("sparse_infill_pattern", "lightning"),
        ("sparse_infill_density", density),
        ("wall_generator", wall_generator),
        ("skirt_loops", "0"),
        ("brim_type", "no_brim"),
        ("enable_arc_fitting", "0"),
    ] {
        process[key] = json!(value);
    }
    let process_path = root.join(format!("process-{label}.json"));
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = root.join("sloped_dome.stl");
    build_sloped_dome_stl(&model);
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

/// `FillLightning::Generator::generateTrees` (`Generator.cpp:221-252`) keeps
/// `outlines_locator.bbox()` undefined across empty top layers so off-origin
/// upper sparse islands do not pull the `EdgeGrid` origin to `(0, 0)`.
#[test]
fn lightning_off_origin_dome_35_classic_matches_native() {
    run_sloped_dome_case("35-classic", "35%", "classic");
}

#[test]
fn lightning_off_origin_dome_60_classic_matches_native() {
    run_sloped_dome_case("60-classic", "60%", "classic");
}

#[test]
fn lightning_off_origin_dome_60_arachne_matches_native() {
    run_sloped_dome_case("60-arachne", "60%", "arachne");
}
