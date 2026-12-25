use std::{fs, path::Path};

use super::{compare_changed_process_file, temp_root};
use crate::runner::OrcaRunner;

/// Writes a 2-layer faceted tapered strip whose Arachne transitions cross
/// multiple central skeleton edges, exercising the per-step `float` rounding of
/// `rest` in `SkeletalTrapezoidation::generateTransitionEnd` (`:1129`).
fn write_tapered_strip_stl(path: &Path) {
    let step = 55_usize;
    let w0 = 0.30 + (step % 10) as f64 * 0.021;
    let w1 = 1.55 + (step / 10) as f64 * 0.053;
    let length = 14.0_f64;
    let segments = 14_usize;
    let ox = (step % 8) as f64 * 18.0;
    let oy = (step / 8) as f64 * 4.0;
    let mut poly = Vec::with_capacity((segments + 1) * 2);
    for i in 0..=segments {
        let t = i as f64 / segments as f64;
        let wobble = if i > 0 && i < segments {
            0.06 * (i as f64 * 1.1 + step as f64).sin()
        } else {
            0.0
        };
        poly.push((
            i as f64 * length / segments as f64,
            0.5 * (w0 + (w1 - w0) * t) + wobble,
        ));
    }
    for i in (0..=segments).rev() {
        let t = i as f64 / segments as f64;
        let wobble = if i > 0 && i < segments {
            0.06 * (i as f64 * 0.9 + step as f64).cos()
        } else {
            0.0
        };
        poly.push((
            i as f64 * length / segments as f64,
            -0.5 * (w0 + (w1 - w0) * t) + wobble,
        ));
    }
    let count = poly.len();
    let cx = poly.iter().map(|(x, _)| *x).sum::<f64>() / count as f64 + ox;
    let cy = poly.iter().map(|(_, y)| *y).sum::<f64>() / count as f64 + oy;
    let z1 = 0.4_f32;
    let mut tris = Vec::with_capacity(count * 4);
    for i in 0..count {
        let j = (i + 1) % count;
        let (x0, y0) = ((poly[i].0 + ox) as f32, (poly[i].1 + oy) as f32);
        let (x1, y1) = ((poly[j].0 + ox) as f32, (poly[j].1 + oy) as f32);
        let (cx, cy) = (cx as f32, cy as f32);
        tris.push([[cx, cy, 0.0], [x1, y1, 0.0], [x0, y0, 0.0]]);
        tris.push([[cx, cy, z1], [x0, y0, z1], [x1, y1, z1]]);
        tris.push([[x0, y0, 0.0], [x1, y1, 0.0], [x1, y1, z1]]);
        tris.push([[x0, y0, 0.0], [x1, y1, z1], [x0, y0, z1]]);
    }
    let mut bytes = Vec::with_capacity(84 + tris.len() * 50);
    bytes.extend_from_slice(&[0_u8; 80]);
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for tri in tris {
        for _ in 0..3 {
            bytes.extend_from_slice(&0.0_f32.to_le_bytes());
        }
        for vertex in tri {
            for coord in vertex {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn arachne_transition_rest_rounds_to_float_each_step() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-large-arachne-rest-");
    let model = root.join("tapered_strip.stl");
    write_tapered_strip_stl(&model);
    compare_changed_process_file(
        &runner,
        &root,
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[
            ("wall_generator", "arachne"),
            ("wall_loops", "4"),
            ("top_shell_layers", "0"),
            ("bottom_shell_layers", "0"),
            ("top_shell_thickness", "0"),
            ("bottom_shell_thickness", "0"),
            ("sparse_infill_density", "0%"),
        ],
        &model,
    );
}
