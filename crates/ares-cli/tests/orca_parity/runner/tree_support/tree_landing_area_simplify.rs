//! Organic tree radius-0 placeable landing-area simplification parity
//! (`TreeModelVolumes.cpp:594-620`).

use std::f32::consts::TAU;
use std::fs;

use serde_json::json;

use super::super::{CaseInputs, OrcaRunner, application, repo_root};
use crate::option_coverage::normal_support_output::has_support_extrusion;
use crate::{self as parity, presets::VendorProfiles};

fn push_vec3(out: &mut Vec<u8>, v: [f32; 3]) {
    for c in v {
        out.extend_from_slice(&c.to_le_bytes());
    }
}

fn push_tri(out: &mut Vec<u8>, tri: [[f32; 3]; 3]) {
    let [a, b, c] = tri;
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let unit = if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 0.0, 1.0]
    };
    push_vec3(out, unit);
    for vertex in tri {
        push_vec3(out, vertex);
    }
    out.extend_from_slice(&0u16.to_le_bytes());
}

fn push_box(out: &mut Vec<u8>, min: [f32; 3], max: [f32; 3]) {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let quads = [
        [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]],
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
    ];
    for q in quads {
        push_tri(out, [q[0], q[1], q[2]]);
        push_tri(out, [q[0], q[2], q[3]]);
    }
}

fn push_lobed_frustum(out: &mut Vec<u8>) {
    let n = 80usize;
    let ring = |x: f32, r: f32, z: f32, phase: f32| -> Vec<[f32; 3]> {
        (0..n)
            .map(|i| {
                let a = TAU * (i as f32) / (n as f32);
                let rr = r + 1.2 * (5.0 * a + phase).cos();
                [x + rr * a.cos(), rr * a.sin(), z]
            })
            .collect()
    };
    let bottom = ring(0.0, 10.0, 1.0, 0.0);
    let top = ring(1.0, 5.5, 6.0, 0.25);
    let bc = [0.0, 0.0, 1.0];
    let uc = [1.0, 0.0, 6.0];
    for i in 0..n {
        let j = (i + 1) % n;
        push_tri(out, [bc, bottom[j], bottom[i]]);
        push_tri(out, [uc, top[i], top[j]]);
        push_tri(out, [bottom[i], bottom[j], top[j]]);
        push_tri(out, [bottom[i], top[j], top[i]]);
    }
}

fn enclosed_lobed_landing_stl() -> Vec<u8> {
    // 392-triangle enclosed tray with a 5-lobed twisted frustum beneath an
    // internal overhang so organic tree branches route via to-model landing
    // areas (`TreeModelVolumes::calculateCollision` placeable simplification).
    let boxes = [
        ([-14.0, -14.0, 0.0], [14.0, 14.0, 1.0]),
        ([-14.0, -14.0, 1.0], [-12.0, 14.0, 15.0]),
        ([12.0, -14.0, 1.0], [14.0, 14.0, 15.0]),
        ([-12.0, -14.0, 1.0], [12.0, -12.0, 15.0]),
        ([-12.0, 12.0, 1.0], [12.0, 14.0, 15.0]),
        ([-14.0, -5.0, 13.0], [9.0, 5.0, 15.0]),
    ];
    let tri_count = (boxes.len() * 12 + 80 * 4) as u32;
    let mut out = Vec::with_capacity(84 + tri_count as usize * 50);
    out.resize(80, 0);
    out.extend_from_slice(&tri_count.to_le_bytes());
    for (min, max) in boxes {
        push_box(&mut out, min, max);
    }
    push_lobed_frustum(&mut out);
    out
}

#[test]
fn organic_tree_to_model_landing_area_simplifies_before_caching() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "Prusa").unwrap();
    let selection = parity::select_printer(&profiles, "Prusa", "Prusa MK4 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    parity::normalize_process_defaults(&machine, &mut process);
    let settings = [
        ("enable_support", "1"),
        ("support_type", "tree(auto)"),
        ("support_style", "default"),
        ("support_on_build_plate_only", "0"),
        ("tree_support_tip_diameter", "1.2"),
        ("raft_layers", "0"),
        ("wall_loops", "1"),
        ("sparse_infill_density", "0%"),
    ];
    for (key, value) in settings {
        process.insert(key.into(), json!(value));
    }
    let mut filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    parity::normalize_filament_defaults(&mut filaments);
    let temp = tempfile::tempdir().unwrap();
    let stl_path = temp.path().join("enclosed_lobed_landing.stl");
    fs::write(&stl_path, enclosed_lobed_landing_stl()).unwrap();
    let exported = runner
        .export_case(
            &CaseInputs {
                label: "tree-support/auto/organic/landing-area-simplify",
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &parity::smoke_overrides(),
            &stl_path,
        )
        .unwrap();
    for (key, _) in settings {
        application::verify_value(&exported.project, key, &process[key]).unwrap();
    }
    let sliced = runner.slice_case(&exported).unwrap();
    let outcome = parity::compare_case(&sliced);
    assert!(has_support_extrusion(
        std::str::from_utf8(&sliced.reference).unwrap()
    ));
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}
