//! `GCode.cpp:8098-8128`: object-end labels and nominal Z restore flush when
//! leaving a mixed-color sublayer block, before layer-end retract/wipe.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const OVERHANG: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/overhang-speed-off.3mf");
const THREE_COMPONENTS: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/three-components-split.3mf");

fn patch_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                config.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, changes: &[(&str, Value)], expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(OVERHANG, changes);
    let case = NativeCase::slice(&runner, &project, &format!("mixed-sublayer-label-{label}-"));
    assert!(case.native.contains(expected), "{label}: {expected}");
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn check_three_components(label: &str, changes: &[(&str, Value)], expected: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut all = vec![
        ("printer_structure", json!("i3")),
        ("sparse_infill_density", json!("0%")),
        ("top_shell_layers", json!("0")),
        ("bottom_shell_layers", json!("0")),
        ("filament_mixed_components", json!(["", "", "", "1,2"])),
        (
            "filament_mixed_sublayer_ratios",
            json!(["", "", "", "0.5,0.5"]),
        ),
    ];
    all.extend(changes.iter().cloned());
    let project = patch_settings(THREE_COMPONENTS, &all);
    let case = NativeCase::slice(&runner, &project, &format!("mixed-sublayer-label-{label}-"));
    if let Some(expected) = expected {
        assert!(case.native.contains(expected), "{label}: {expected}");
    }
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn bbl_object_end_label_flushes_before_wipe() {
    check(
        "bbl",
        &[("layer_height", json!("0.08"))],
        "; stop printing object, unique label id: 1\nM625\n",
    );
}

#[test]
fn klipper_object_end_label_flushes_before_wipe() {
    check(
        "klipper",
        &[
            ("layer_height", json!("0.08")),
            ("printer_model", json!("Creality Ender-3")),
            ("gcode_flavor", json!("klipper")),
            ("exclude_object", json!("1")),
        ],
        "EXCLUDE_OBJECT_END NAME=half.stl_id_0_copy_0\n",
    );
}

#[test]
fn marlin_object_end_label_flushes_before_wipe() {
    check(
        "marlin",
        &[
            ("layer_height", json!("0.08")),
            ("printer_model", json!("Creality Ender-3")),
            ("gcode_flavor", json!("marlin2")),
            ("exclude_object", json!("1")),
            ("use_relative_e_distances", json!("0")),
        ],
        "M486 S-1\n",
    );
}

#[test]
fn object_end_label_flushes_before_tower_followed_layer_end() {
    check(
        "tower",
        &[
            ("layer_height", json!("0.08")),
            ("enable_prime_tower", json!("1")),
            ("wipe_tower_x", json!(["200"])),
            ("wipe_tower_y", json!(["200"])),
        ],
        "; WIPE_TOWER_START\n",
    );
}

#[test]
fn mixed_sublayer_layer_end_flushes_before_outer_wall_tool_end() {
    check_three_components(
        "three-outer-wall",
        &[("outer_wall_filament_id", json!("3"))],
        Some("; stop printing object, unique label id: 45\nM625\n"),
    );
}

#[test]
fn mixed_sublayer_layer_end_flushes_before_inner_wall_tool_end() {
    check_three_components(
        "three-inner-wall",
        &[("inner_wall_filament_id", json!("3"))],
        Some("; stop printing object, unique label id: 45\nM625\n"),
    );
}

#[test]
fn mixed_sublayer_layer_end_flushes_exclude_object_end_before_wipe() {
    check_three_components(
        "three-klipper",
        &[
            ("outer_wall_filament_id", json!("3")),
            ("printer_model", json!("Creality Ender-3")),
            ("gcode_flavor", json!("klipper")),
            ("exclude_object", json!("1")),
        ],
        Some("EXCLUDE_OBJECT_END NAME=cube0.stl_id_0_copy_0\n"),
    );
}

#[test]
fn mixed_sublayer_layer_end_with_only_normal_last_tool_stays_equal() {
    check_three_components("three-control", &[], None);
}

#[test]
fn mixed_sublayer_layer_end_with_normal_last_tool_and_tower_stays_equal() {
    check_three_components(
        "three-outer-wall-tower",
        &[
            ("outer_wall_filament_id", json!("3")),
            ("enable_prime_tower", json!("1")),
            ("wipe_tower_x", json!(["200"])),
            ("wipe_tower_y", json!(["200"])),
        ],
        None,
    );
}
