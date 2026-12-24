//! Object-scoped motion config state (`GCode.cpp:6653,7627-7628,7861-7862`):
//! each object's `PrintObjectConfig` fields apply at the same emission
//! points as Native, including between-object layer changes, skirt/brim,
//! tool changes and the last object's layers.

use super::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive};
use serde_json::Value;

const TWO_OBJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const THREE_BY_OBJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/by-object-first-layer-order/three-object-pool.3mf");
const THREE_BY_LAYER: &[u8] =
    include_bytes!("../../../../../tests/parity/per-object-skirt/transitive.3mf");
const SKIRT_BRIM: &[u8] =
    include_bytes!("../../../../../tests/parity/per-object-skirt-brim-types/auto-combined.3mf");
const TOWER: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/enabled.3mf");
const DIFFERENT_HEIGHTS: &[u8] =
    include_bytes!("../../../../../tests/parity/physical-layer-nominal-z/different-heights.3mf");
const BELT: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-two-slots.3mf"
);

fn insert_metadata(xml: &str, marker: &str, key: &str, value: &str) -> String {
    let start = xml.find(marker).unwrap();
    let end = xml[start..].find('>').unwrap() + start + 1;
    format!(
        "{}<metadata key=\"{key}\" value=\"{value}\"/>{}",
        &xml[..end],
        &xml[end..]
    )
}

fn object_override(project: &[u8], oid: &str, key: &str, value: &str) -> Vec<u8> {
    let marker = format!("<object id=\"{oid}\"");
    rewrite_archive(project, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| insert_metadata(text, &marker, key, value))
    })
}

fn part_override(project: &[u8], marker: &str, key: &str, value: &str) -> Vec<u8> {
    rewrite_archive(project, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| insert_metadata(text, marker, key, value))
    })
}

fn setting(project: &[u8], key: &str, value: Value) -> Vec<u8> {
    rewrite_archive(project, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings[key] = value.clone();
        Some(settings.to_string())
    })
}

fn compare(label: &str, project: &[u8]) -> String {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let case = NativeCase::slice(&runner, project, label);
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 24, 0, 0, 0,
    ));
    case.native
}

#[test]
fn object_acceleration_first_and_second_override() {
    let first = object_override(TWO_OBJECT, "2", "outer_wall_acceleration", "1234");
    let native = compare("object-accel-first-", &first);
    assert!(native.contains("M204 S1234"));
    let second = object_override(TWO_OBJECT, "4", "outer_wall_acceleration", "1234");
    let native = compare("object-accel-second-", &second);
    assert!(native.contains("M204 S1234"));
}

#[test]
fn object_acceleration_both_different_values() {
    let project = object_override(TWO_OBJECT, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "4", "outer_wall_acceleration", "2345");
    let native = compare("object-accel-both-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_acceleration_by_object_three_objects() {
    let project = setting(
        THREE_BY_OBJECT,
        "default_acceleration",
        serde_json::json!(["10000"]),
    );
    let project = object_override(&project, "6", "outer_wall_acceleration", "1234");
    let native = compare("object-accel-by-object-", &project);
    assert!(native.contains("M204 S1234"));
}

#[test]
fn object_acceleration_third_object_without_override() {
    let project = setting(
        THREE_BY_LAYER,
        "default_acceleration",
        Value::String("10000".into()),
    );
    let project = object_override(&project, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "4", "outer_wall_acceleration", "2345");
    let native = compare("object-accel-third-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_acceleration_skirt_and_brim() {
    let project = setting(
        SKIRT_BRIM,
        "default_acceleration",
        Value::String("10000".into()),
    );
    let project = object_override(&project, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "3", "outer_wall_acceleration", "2345");
    let native = compare("object-accel-skirt-brim-", &project);
    assert!(native.contains(";TYPE:Skirt") && native.contains(";TYPE:Brim"));
}

#[test]
fn object_acceleration_prime_tower_two_filaments() {
    let project = object_override(TOWER, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "4", "default_acceleration", "2345");
    let project = object_override(&project, "4", "travel_acceleration", "3456");
    let native = compare("object-accel-tower-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_travel_acceleration_and_jerk() {
    let project = object_override(TWO_OBJECT, "2", "travel_acceleration", "1234");
    let project = object_override(&project, "2", "travel_jerk", "13");
    let project = object_override(&project, "4", "travel_acceleration", "2345");
    let project = object_override(&project, "4", "travel_jerk", "17");
    let native = compare("object-travel-accel-jerk-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_initial_layer_acceleration_and_jerk() {
    let project = object_override(TWO_OBJECT, "2", "initial_layer_acceleration", "1234");
    let project = object_override(&project, "2", "initial_layer_jerk", "13");
    let project = object_override(&project, "4", "initial_layer_acceleration", "2345");
    let project = object_override(&project, "4", "initial_layer_jerk", "17");
    let native = compare("object-initial-layer-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_acceleration_different_heights_last_layers() {
    let project = object_override(DIFFERENT_HEIGHTS, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "4", "outer_wall_acceleration", "2345");
    let native = compare("object-accel-heights-", &project);
    assert!(native.contains("M204 S1234") && native.contains("M204 S2345"));
}

#[test]
fn object_acceleration_belt_printer() {
    let project = object_override(BELT, "2", "outer_wall_acceleration", "1234");
    let project = object_override(&project, "4", "outer_wall_acceleration", "2345");
    let native = compare("object-accel-belt-", &project);
    assert!(native.contains("ACCEL=1234") && native.contains("ACCEL=2345"));
}

#[test]
fn object_support_speed_per_object() {
    let project = object_override(TWO_OBJECT, "2", "support_speed", "77");
    let project = object_override(&project, "4", "support_interface_speed", "88");
    let project = setting(&project, "enable_support", Value::String("1".into()));
    let project = part_override(
        &project,
        "<part id=\"1\" subtype=\"normal_part\">",
        "support_speed",
        "66",
    );
    compare("object-support-speed-", &project);
}
