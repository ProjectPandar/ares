use std::{fmt::Write as _, fs, path::Path};

use super::{compare_changed_process_file, temp_root};
use crate::runner::OrcaRunner;

fn push_box(tris: &mut Vec<[[f32; 3]; 3]>, min: [f32; 3], max: [f32; 3]) {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let corners = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let faces = [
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
    ];
    for [a, b, c] in faces {
        tris.push([corners[a], corners[b], corners[c]]);
    }
}

/// Writes a 63-triangle OBJ with a back-to-back oppositely-wound baffle pair
/// outside a symmetric box and a pivot triangle whose X sum (`0x4170_0001`)
/// shares `sum / 3.0_f32` with the baffle's X sum (`0x4170_0002`) but differs
/// under `sum * (1.0_f32 / 3.0_f32)` (`AABBTreeIndirect.hpp:710`).
fn write_baffle_box_obj(path: &Path) {
    let s1 = f32::from_bits(0x4170_0001);
    let s2 = f32::from_bits(0x4170_0002);
    let (xa, xb) = (5.0_f32, 5.0_f32);
    let xc = s2 - (xa + xb);
    let (pa, pb) = (5.0_f32, 5.0_f32);
    let pc = s1 - (pa + pb);

    let ta = [[xa, -5.5, 0.0], [xb, 5.5, 0.0], [xc, 0.0, 12.0]];
    let tb = [[xb, 5.5, 0.0], [xa, -5.5, 0.0], [xc, 0.0, 12.0]];
    let piv = [[pa, -5.5, 0.0], [pb, -5.49, 0.0], [pc, -5.495, 0.01]];

    let mut tris = Vec::with_capacity(63);
    tris.push(ta);
    tris.push(tb);
    push_box(&mut tris, [-4.5, -4.5, 0.0], [4.5, 4.5, 1.2]);
    for sx in [-1, 1] {
        for sy in [-1, 1] {
            let (x0, x1) = if sx > 0 { (9.8, 10.0) } else { (-10.0, -9.8) };
            let (y0, y1) = if sy > 0 { (5.8, 6.0) } else { (-6.0, -5.8) };
            push_box(&mut tris, [x0, y0, 0.0], [x1, y1, 0.2]);
        }
    }
    tris.push(piv);

    let mut out = String::new();
    for (idx, [v0, v1, v2]) in tris.iter().enumerate() {
        let base = idx * 3 + 1;
        for [x, y, z] in [v0, v1, v2] {
            writeln!(out, "v {x} {y} {z}").unwrap();
        }
        writeln!(out, "f {} {} {}", base, base + 1, base + 2).unwrap();
    }
    fs::write(path, out).unwrap();
}

#[test]
fn seam_bvh_centroid_uses_float_reciprocal_multiply() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-large-seam-bvh-centroid-");
    let model = root.join("baffle_box.obj");
    write_baffle_box_obj(&model);
    compare_changed_process_file(
        &runner,
        &root,
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[],
        &model,
    );
}
