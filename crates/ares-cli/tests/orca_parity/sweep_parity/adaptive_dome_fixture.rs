//! Inline dome-with-internal-cavities STL fixture shared by adaptive octree and hook parity tests.

use std::{f64::consts::PI, ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

type Tri = ([f32; 3], [f32; 3], [f32; 3]);

pub(super) fn check_dome_process(prefix: &str, overrides: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(prefix);
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    for (key, value) in overrides {
        process[*key] = value.clone();
    }
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    let model = root.join("dome_cavities.stl");
    write_dome_cavities_stl(&model);

    let settings = format!(
        "{};{}",
        fixtures.join("machine.json").display(),
        process_path.display()
    );
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        fixtures.join("filament_1.json").into_os_string(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

fn write_dome_cavities_stl(path: &Path) {
    let mut tris = Vec::new();
    let segs = 28usize;
    let rings = 10usize;
    let radius = 15.0_f64;
    let z_base = 3.0_f64;
    let c0 = [0.0_f32, 0.0, 0.0];
    let ring = |r: f64, z: f64| -> Vec<[f32; 3]> {
        (0..segs)
            .map(|i| {
                let a = 2.0 * PI * (i as f64) / (segs as f64);
                [(r * a.cos()) as f32, (r * a.sin()) as f32, z as f32]
            })
            .collect()
    };
    let ring0 = ring(radius, 0.0);
    let mut prev = ring(radius, z_base);
    for i in 0..segs {
        let j = (i + 1) % segs;
        tris.push((c0, ring0[j], ring0[i]));
        tris.push((ring0[i], ring0[j], prev[j]));
        tris.push((ring0[i], prev[j], prev[i]));
    }
    for r in 1..rings {
        let phi = (PI / 2.0) * (r as f64 / rings as f64);
        let cur = ring(radius * phi.cos(), z_base + radius * phi.sin());
        for i in 0..segs {
            let j = (i + 1) % segs;
            tris.push((prev[i], prev[j], cur[j]));
            tris.push((prev[i], cur[j], cur[i]));
        }
        prev = cur;
    }
    let ct = [0.0_f32, 0.0, prev[0][2]];
    for i in 0..segs {
        let j = (i + 1) % segs;
        tris.push((prev[i], prev[j], ct));
    }
    push_box(&mut tris, [-7.0, -4.0, 2.0], [-1.0, 4.0, 8.0], true);
    push_box(&mut tris, [2.0, -5.0, 4.0], [8.0, 3.0, 10.5], true);
    push_box(&mut tris, [13.0, -4.0, 6.0], [20.0, 4.0, 9.0], false);

    let mut bytes = Vec::with_capacity(84 + tris.len() * 50);
    bytes.extend_from_slice(&[0_u8; 80]);
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for (a, b, c) in tris {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let inv = if len > 0.0 { 1.0 / len } else { 1.0 };
        for p in [[n[0] * inv, n[1] * inv, n[2] * inv], a, b, c] {
            for coord in p {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn push_box(tris: &mut Vec<Tri>, lo: [f32; 3], hi: [f32; 3], invert: bool) {
    let v = [
        [lo[0], lo[1], lo[2]],
        [hi[0], lo[1], lo[2]],
        [hi[0], hi[1], lo[2]],
        [lo[0], hi[1], lo[2]],
        [lo[0], lo[1], hi[2]],
        [hi[0], lo[1], hi[2]],
        [hi[0], hi[1], hi[2]],
        [lo[0], hi[1], hi[2]],
    ];
    let faces = [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 4, 7, 3],
        [1, 2, 6, 5],
    ];
    for [a, b, c, d] in faces {
        if invert {
            tris.push((v[a], v[c], v[b]));
            tris.push((v[a], v[d], v[c]));
        } else {
            tris.push((v[a], v[b], v[c]));
            tris.push((v[a], v[c], v[d]));
        }
    }
}
