//! `ToolOrdering.cpp:122-178,865-867`, `Print.cpp:3242-3263,3822-3862`:
//! first-layer extruder override and mixed resolution select the brim owner.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

const BASE: &str = "tests/parity/power-loss-recovery/target-by-layer.3mf";

fn patch_config(data: &[u8], overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut config: Value = serde_json::from_slice(data).unwrap();
    let map = config.as_object_mut().unwrap();
    for (key, value) in overrides {
        map.insert((*key).to_owned(), value.clone());
    }
    serde_json::to_vec(&config).unwrap()
}

fn project(overrides: &[(&str, Value)], tool_change_z: &str) -> Vec<u8> {
    let source = fs::read(repo_root().join(BASE)).unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if name == "Metadata/custom_gcode_per_layer.xml" {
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
        let xml = format!(
            "<custom_gcodes_per_layer><plate><plate_info id=\"1\"/>\
             <layer top_z=\"{tool_change_z}\" type=\"2\" extruder=\"2\" color=\"\" extra=\"\" gcode=\"tool_change\"/>\
             <mode value=\"MultiAsSingle\"/></plate></custom_gcodes_per_layer>"
        );
        writer
            .start_file(
                "Metadata/custom_gcode_per_layer.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(xml.as_bytes()).unwrap();
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check(prefix: &str, overrides: &[(&str, Value)], tool_change_z: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project(overrides, tool_change_z), prefix);
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn brim_overrides() -> [(&'static str, Value); 2] {
    [
        ("brim_type", json!("outer_only")),
        ("brim_width", json!("4")),
    ]
}

#[test]
fn first_layer_filament_change_keeps_brim_matches_native() {
    check("brim-override-first-layer-", &brim_overrides(), "0.1");
}

#[test]
fn later_layer_filament_change_brim_control_matches_native() {
    check("brim-override-later-layer-", &brim_overrides(), "1.92");
}

#[test]
fn flush_into_objects_with_first_layer_change_matches_native() {
    let mut overrides = brim_overrides().to_vec();
    overrides.push(("flush_into_objects", json!("1")));
    check("brim-override-flush-objects-", &overrides, "0.1");
}

#[test]
fn per_object_skirt_with_first_layer_change_matches_native() {
    let mut overrides = brim_overrides().to_vec();
    overrides.extend([
        ("skirt_type", json!("perobject")),
        ("skirt_loops", json!("1")),
        ("skirt_distance", json!("2")),
        ("skirt_height", json!("1")),
    ]);
    check("brim-override-per-object-skirt-", &overrides, "1.92");
}

#[test]
fn support_and_raft_with_first_layer_change_matches_native() {
    let mut overrides = brim_overrides().to_vec();
    overrides.extend([
        ("enable_support", json!("1")),
        ("support_type", json!("normal(auto)")),
        ("raft_layers", json!("1")),
    ]);
    check("brim-override-support-raft-", &overrides, "0.1");
}

#[test]
fn soluble_override_brim_owner_matches_native() {
    let mut overrides = brim_overrides().to_vec();
    overrides.extend([
        ("flush_into_objects", json!("1")),
        ("filament_soluble", json!(["0", "1"])),
    ]);
    check("brim-override-soluble-", &overrides, "0.1");
}
