//! `ToolOrdering.cpp:122-178,448,484,781-900,3394-3407,3495,3613-3614`:
//! `WipingExtrusions` resolves `LayerTools::extruder_override` and
//! `mixed_filament_resolution` at different phases: collection-time
//! `something_overridable` sees the override but the unresolved mixed slot,
//! while assignment-time checks see the resolved tool.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/tool-change-override-wiping/project.3mf");

fn patch_config(data: &[u8], overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut config: Value = serde_json::from_slice(data).unwrap();
    let map = config.as_object_mut().unwrap();
    for (key, value) in overrides {
        map.insert((*key).to_owned(), value.clone());
    }
    serde_json::to_vec(&config).unwrap()
}

pub(super) fn patch_project(
    base: &str,
    overrides: &[(&str, Value)],
    custom_gcode: Option<&str>,
) -> Vec<u8> {
    let source = fs::read(repo_root().join(base)).unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if custom_gcode.is_some() && name == "Metadata/custom_gcode_per_layer.xml" {
                continue;
            }
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                data = patch_config(&data, overrides);
            }
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        if let Some(xml) = custom_gcode {
            writer
                .start_file(
                    "Metadata/custom_gcode_per_layer.xml",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check(project: &[u8], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, prefix);
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

#[test]
fn tool_change_override_wipe_infill_order_matches_native() {
    check(PROJECT, "tool-change-override-wiping-");
}

#[test]
fn wiping_something_overridable_uses_unresolved_mixed_slot() {
    check(
        &patch_project(
            "tests/parity/mixed-filament-runtime/gradient-all.3mf",
            &[
                ("filament_soluble", json!(["0", "0", "1"])),
                ("flush_into_objects", json!("1")),
                ("flush_into_infill", json!("0")),
                ("inner_wall_filament_id", json!("3")),
                ("top_surface_filament_id", json!("2")),
                ("is_infill_first", json!("1")),
                ("enable_prime_tower", json!("1")),
            ],
            None,
        ),
        "wiping-mixed-unresolved-overridable-",
    );
}

#[test]
fn wiping_something_overridable_uses_unresolved_painted_mixed_slot() {
    check(
        &patch_project(
            "tests/parity/mixed-filament-runtime/painted-gradient.3mf",
            &[
                ("filament_soluble", json!(["0", "0", "1"])),
                ("flush_into_infill", json!("1")),
                ("flush_into_objects", json!("1")),
                ("internal_solid_filament_id", json!("2")),
                ("bottom_surface_filament_id", json!("2")),
                ("inner_wall_filament_id", json!("1")),
                ("enable_mixed_color_sublayer", json!("0")),
                ("enable_prime_tower", json!("1")),
            ],
            None,
        ),
        "wiping-painted-mixed-unresolved-overridable-",
    );
}

#[test]
fn wiping_override_soluble_uses_layer_override_filament() {
    let custom = concat!(
        "<custom_gcodes_per_layer><plate><plate_info id=\"1\"/>",
        "<layer top_z=\"1.92\" type=\"2\" extruder=\"2\" color=\"\" extra=\"\" gcode=\"tool_change\"/>",
        "<mode value=\"MultiAsSingle\"/></plate></custom_gcodes_per_layer>"
    );
    check(
        &patch_project(
            "tests/parity/power-loss-recovery/target-by-layer.3mf",
            &[
                ("filament_soluble", json!(["1", "0"])),
                ("flush_into_objects", json!("1")),
            ],
            Some(custom),
        ),
        "wiping-override-soluble-",
    );
}
