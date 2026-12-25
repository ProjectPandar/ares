//! Organic tree double-wall area threshold parity above Z=100 mm
//! (`SupportParameters.hpp:203-205`, `SupportCommon.cpp:717-719,1955-1958`).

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

fn push_box(out: &mut Vec<u8>, min: [f32; 3], max: [f32; 3]) {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [0.0, 0.0, -1.0],
            [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]],
        ),
        (
            [0.0, 0.0, 1.0],
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        ),
        (
            [0.0, -1.0, 0.0],
            [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        ),
        (
            [0.0, 1.0, 0.0],
            [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        ),
        (
            [-1.0, 0.0, 0.0],
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
        ),
        (
            [1.0, 0.0, 0.0],
            [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        ),
    ];
    for (normal, quad) in faces {
        for tri in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
            push_vec3(out, normal);
            for vertex in tri {
                push_vec3(out, vertex);
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    }
}

fn tall_overhang_tower_stl() -> Vec<u8> {
    // 24-triangle 106 mm tower with a top ledge at Z=104..106 mm so organic
    // tree branches cross Z=100 mm with cross-sectional diameter below 5 mm.
    let boxes = [
        ([0.0, 0.0, 0.0], [8.0, 8.0, 106.0]),
        ([8.0, 0.0, 104.0], [16.0, 8.0, 106.0]),
    ];
    let tri_count = (boxes.len() * 12) as u32;
    let mut out = Vec::with_capacity(84 + tri_count as usize * 50);
    out.resize(80, 0);
    out.extend_from_slice(&tri_count.to_le_bytes());
    for (min, max) in boxes {
        push_box(&mut out, min, max);
    }
    out
}

#[test]
fn organic_tree_above_100mm_uses_configured_double_wall_threshold() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Creality",
    )
    .unwrap();
    let selection =
        parity::select_printer(&profiles, "Creality", "Creality Ender-3 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    parity::normalize_process_defaults(&machine, &mut process);
    let settings = [
        ("enable_support", "1"),
        ("support_type", "tree(auto)"),
        ("support_style", "default"),
        ("support_base_pattern", "default"),
        ("tree_support_wall_count", "0"),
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
    let stl_path = temp.path().join("tall_overhang_tower.stl");
    fs::write(&stl_path, tall_overhang_tower_stl()).unwrap();
    let exported = runner
        .export_case(
            &CaseInputs {
                label: "tree-support/auto/organic/tall-double-wall-threshold",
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
