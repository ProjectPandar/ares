//! Parity for `ExtrusionProcessor.hpp:374-431`: curled-perimeter curvature
//! stores segment lengths in `std::vector<float>`, skips loops with
//! `accumulated_distance <= EPSILON`, accumulates backward/forward walk
//! distances in `f32`, and divides `angle(...) / window_size` in `f64` before
//! narrowing to `f32`.

use std::{fmt::Write as _, fs};

use serde_json::json;

use super::{Preset, compare_changed_presets_at};
use crate::{case_support::sweep_parity::temp_root, runner::OrcaRunner};

#[test]
fn curled_tiny_loop_f32_curvature_walk_matches_native() {
    run_case("tiny-loop-curled-on", 0.2380, "1");
}

#[test]
fn curled_tiny_loop_slowdown_disabled_control_matches_native() {
    run_case("tiny-loop-curled-off", 0.2380, "0");
}

#[test]
fn curled_neighbor_radius_control_matches_native() {
    run_case("neighbor-radius-curled-on", 0.2320, "1");
}

fn run_case(label: &str, rin: f64, slowdown_for_curled_perimeters: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("curled-curvature-f32-{label}-"));
    let model = root.join("tiny_overhang_triangle.stl");
    fs::write(&model, build_tiny_overhang_triangle_stl(rin)).unwrap();
    let changes = [
        (Preset::Process, "wall_generator", json!("classic")),
        (Preset::Process, "wall_loops", json!("1")),
        (Preset::Process, "sparse_infill_density", json!("0%")),
        (Preset::Process, "top_shell_layers", json!("0")),
        (Preset::Process, "bottom_shell_layers", json!("0")),
        (Preset::Process, "enable_support", json!("0")),
        (Preset::Process, "enable_arc_fitting", json!("0")),
        (Preset::Process, "slow_down_for_overhangs", json!("1")),
        (
            Preset::Process,
            "slowdown_for_curled_perimeters",
            json!(slowdown_for_curled_perimeters),
        ),
        (Preset::Process, "detect_overhang_wall", json!("0")),
        (Preset::Process, "brim_type", json!("no_brim")),
        (Preset::Process, "resolution", json!("0")),
        (
            Preset::Filament,
            "slow_down_for_layer_cooling",
            json!(["0"]),
        ),
    ];
    compare_changed_presets_at(
        &runner,
        &root,
        ("Prusa", "Prusa MK4S 0.4 nozzle"),
        &changes,
        &model,
    );
}

fn build_tiny_overhang_triangle_stl(rin: f64) -> String {
    let mid = [
        (0.0, rin * 2.0),
        (-rin * 1.75, -rin),
        (rin * 1.68, -rin * 0.97),
    ];
    let base = mid.map(|(x, y)| (x + 0.16, y));
    let top = mid.map(|(x, y)| (x * 2.0, y * 2.0));
    let tiers = [
        (0.0, base),
        (1.05, base),
        (1.06, mid),
        (1.25, mid),
        (1.26, top),
        (1.65, top),
    ];
    let mut verts = Vec::with_capacity(tiers.len() * 3);
    for (z, ring) in tiers {
        for (x, y) in ring {
            verts.push((x, y, z));
        }
    }
    let mut tris = Vec::with_capacity(32);
    tris.push([0usize, 2, 1]);
    for band in 0..5 {
        let o0 = band * 3;
        let o1 = (band + 1) * 3;
        for i in 0..3 {
            let j = (i + 1) % 3;
            tris.push([o0 + i, o0 + j, o1 + j]);
            tris.push([o0 + i, o1 + j, o1 + i]);
        }
    }
    let last = 5 * 3;
    tris.push([last, last + 1, last + 2]);

    let mut stl = String::from("solid tiny_overhang_triangle\n");
    for [a, b, c] in tris {
        let (ax, ay, az) = verts[a];
        let (bx, by, bz) = verts[b];
        let (cx, cy, cz) = verts[c];
        writeln!(
            stl,
            "facet normal 0 0 1\n outer loop\n  vertex {ax:.6} {ay:.6} {az:.6}\n  vertex {bx:.6} {by:.6} {bz:.6}\n  vertex {cx:.6} {cy:.6} {cz:.6}\n endloop\nendfacet"
        )
        .unwrap();
    }
    stl.push_str("endsolid tiny_overhang_triangle\n");
    stl
}
