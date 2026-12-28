//! Organic tree bottom-contact projection seed parity (`SupportCommon.cpp:1761-1814,1892-1898`).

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

fn stepped_overhang_stl() -> Vec<u8> {
    // Stepped double-overhang model: an interior roof at Z=5.0 sits only 3 mm
    // above a wide Z=2.0 floor (10+ mm from every floor edge), forcing organic
    // tree branches to land on the model shelf (bottom_contact at Z=2.2), while
    // a side cantilever at Z=2.4 produces a same-layer top_contact at Z=2.2.
    let boxes = [
        ([0.0, 0.0, 0.0], [32.0, 24.0, 2.0]),
        ([0.0, 0.0, 2.0], [4.0, 34.0, 6.0]),
        ([28.0, 0.0, 2.0], [32.0, 24.0, 6.0]),
        ([4.0, 6.0, 5.0], [28.0, 18.0, 6.0]),
        ([4.0, 26.0, 2.4], [18.0, 34.0, 4.4]),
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

fn compare_stepped_organic(label: &str, overrides: &[(&str, &str)]) {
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
    let base_settings = [
        ("enable_support", "1"),
        ("support_type", "tree(auto)"),
        ("support_style", "default"),
        ("support_on_build_plate_only", "0"),
        ("raft_layers", "0"),
        ("support_threshold_angle", "30"),
        ("support_top_z_distance", "0.2"),
        ("support_bottom_z_distance", "0.2"),
        ("support_interface_top_layers", "2"),
        ("support_interface_bottom_layers", "2"),
    ];
    let settings = base_settings.into_iter().chain(overrides.iter().copied());
    for (key, value) in settings.clone() {
        process.insert(key.into(), json!(value));
    }
    let mut filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    parity::normalize_filament_defaults(&mut filaments);
    let temp = tempfile::tempdir().unwrap();
    let stl_path = temp.path().join("stepped_overhang.stl");
    fs::write(&stl_path, stepped_overhang_stl()).unwrap();
    let exported = runner
        .export_case(
            &CaseInputs {
                label,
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

#[test]
fn organic_bottom_contact_does_not_merge_into_same_layer_top_contact() {
    compare_stepped_organic(
        "tree-support/auto/organic/bottom-contact-seed-top-same-z",
        &[],
    );
}

#[test]
fn organic_bottom_contact_does_not_merge_into_base_with_zero_top_interfaces() {
    compare_stepped_organic(
        "tree-support/auto/organic/bottom-contact-seed-zero-top",
        &[("support_interface_top_layers", "0")],
    );
}
