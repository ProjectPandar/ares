//! Public WASM validation failures carry the Native link target and the
//! warnings collected before the first error (`Plater.cpp:11519-11521,
//! 22931-22932`; `Print.cpp:1972-1985`).
#[path = "wasm_warning_links/support.rs"]
mod support;

use serde_json::{Value, json};
use support::*;

#[test]
fn validation_error_with_object_and_option_matches_native() {
    let original = std::fs::read(repo().join(CANTILEVER)).unwrap();
    let patched = patch_config(&original, |config| {
        config["line_width"] = json!("0.1");
    });
    let path = temp_path("cantilever-line-width.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native) = native_outcome(&path, 1) else {
        return;
    };
    assert_eq!(native.stderr, "Line width too small");
    let metadata = scene_metadata(&original);
    let (object_id, object_name) = scene_object_by_name(&metadata, "cantilever-with-gap");
    let failure = slice_failure(&patched, 1);
    let failure_json: Value = serde_json::from_str(&failure.json()).unwrap();
    assert_eq!(
        failure_json,
        json!({
            "message": native.stderr,
            "target": {
                "objectId": object_id,
                "objectName": object_name,
                "optionKey": "line_width",
            },
            "validation": true,
            "warnings": [],
        })
    );
}

#[test]
fn validation_warning_stays_visible_beside_a_later_error() {
    let original = std::fs::read(repo().join(BELT_FIRST)).unwrap();
    let Some(native_warning) = native_outcome(&repo().join(BELT_FIRST), 1) else {
        return;
    };
    assert_eq!(native_warning.validation.len(), 1);
    let patched = patch_config(&original, |config| {
        config["line_width"] = json!("0.1");
    });
    let path = temp_path("belt-line-width.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native_error) = native_outcome(&path, 1) else {
        return;
    };
    assert_eq!(native_error.stderr, "Line width too small");
    let metadata = scene_metadata(&original);
    let (object_id, object_name) = scene_object_by_name(&metadata, "cube-plate-1.stl");
    let failure = slice_failure(&patched, 1);
    let failure_json: Value = serde_json::from_str(&failure.json()).unwrap();
    assert_eq!(
        failure_json,
        json!({
            "message": native_error.stderr,
            "target": {
                "objectId": object_id,
                "objectName": object_name,
                "optionKey": "line_width",
            },
            "validation": true,
            "warnings": [{
                "kind": "validation",
                "message": native_warning.validation[0],
                "target": {
                    "objectId": object_id,
                    "objectName": object_name,
                    "optionKey": "brim_type",
                },
            }],
        })
    );
}

#[test]
fn same_name_objects_keep_distinct_warning_targets() {
    let original = std::fs::read(repo().join(BELT_BOTH)).unwrap();
    let patched = patch_text(&original, "Metadata/model_settings.config", |text| {
        text.replace("cube-plate-1.stl", "same-name.stl")
            .replace("cube-plate-2.stl", "same-name.stl")
    });
    let metadata = scene_metadata(&patched);
    let (plate1_id, _) = scene_plate_object(&metadata, 0);
    let (plate2_id, plate2_name) = scene_plate_object(&metadata, 1);
    assert_ne!(plate1_id, plate2_id);
    assert_eq!(plate2_name, "same-name.stl");
    let path = temp_path("same-name.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native) = native_outcome(&path, 2) else {
        return;
    };
    assert_eq!(native.validation.len(), 1);
    let warnings = slice_warnings(&patched, 2);
    assert_eq!(
        warnings,
        vec![json!({
            "kind": "validation",
            "message": native.validation[0],
            "target": {
                "objectId": plate2_id,
                "objectName": plate2_name,
                "optionKey": "brim_type",
            },
        })]
    );
}

#[test]
fn two_sequential_offenders_keep_the_first_link() {
    let input = std::fs::read(repo().join(SEQUENTIAL_CLOSE)).unwrap();
    let path = temp_path("sequential-close.3mf");
    std::fs::write(&path, &input).unwrap();
    let Some(native) = native_outcome(&path, 1) else {
        return;
    };
    assert_eq!(
        native.stderr,
        "S4_second is too close to others, and collisions may be caused."
    );
    let metadata = scene_metadata(&input);
    let (first_id, first_name) = scene_object_by_name(&metadata, "S4_first");
    let (second_id, second_name) = scene_object_by_name(&metadata, "S4_second");
    assert_ne!(first_id, second_id);
    assert_eq!(second_name, "S4_second");
    let failure = slice_failure(&input, 1);
    let failure_json: Value = serde_json::from_str(&failure.json()).unwrap();
    assert_eq!(
        failure_json,
        json!({
            "message": native.stderr,
            "target": {
                "objectId": second_id,
                "instanceId": 0,
                "objectName": second_name,
            },
            "validation": true,
            "warnings": [],
        })
    );
    assert_eq!(first_name, "S4_first");
}

#[test]
fn two_exclusion_offenders_clear_the_link_like_native() {
    let original = std::fs::read(repo().join(SEQUENTIAL_CLOSE)).unwrap();
    let patched = patch_config(&original, |config| {
        config["bed_exclude_area"] = json!(["100x100", "140x100", "140x120", "100x120"]);
    });
    let path = temp_path("sequential-two-exclusions.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native) = native_outcome(&path, 1) else {
        return;
    };
    assert!(native.stderr.contains('\n'));
    let failure = slice_failure(&patched, 1);
    let failure_json: Value = serde_json::from_str(&failure.json()).unwrap();
    assert_eq!(
        failure_json,
        json!({
            "message": native.stderr,
            "validation": true,
            "warnings": [],
        })
    );
}

#[test]
fn layered_warning_with_two_offenders_keeps_first_link() {
    let original = std::fs::read(repo().join(TWO_OBJECTS)).unwrap();
    let patched = patch_text(&original, "3D/3dmodel.model", |text| {
        text.replace(
            "transform=\"1 0 0 0 1 0 0 0 1 128 122 5\"",
            "transform=\"1 0 0 0 1 0 0 0 1 128 134 5\"",
        )
    });
    let path = temp_path("layered-two-offenders.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native) = native_outcome(&path, 1) else {
        return;
    };
    assert_eq!(native.validation.len(), 1);
    assert!(native.validation[0].starts_with("cube1.stl is too close to others"));
    let metadata = scene_metadata(&patched);
    let (first_id, first_name) = scene_object_by_name(&metadata, "cube0.stl");
    let (second_id, second_name) = scene_object_by_name(&metadata, "cube1.stl");
    assert_ne!(first_id, second_id);
    assert_eq!(second_name, "cube1.stl");
    let warnings = slice_warnings(&patched, 1);
    assert_eq!(
        warnings,
        vec![json!({
            "kind": "validation",
            "message": native.validation[0],
            "target": {
                "objectId": second_id,
                "instanceId": 0,
                "objectName": second_name,
            },
        })]
    );
    assert_eq!(first_name, "cube0.stl");
}

#[test]
fn validation_warning_stays_beside_later_custom_gcode_error() {
    let original = std::fs::read(repo().join(BELT_FIRST)).unwrap();
    let Some(native_warning) = native_outcome(&repo().join(BELT_FIRST), 1) else {
        return;
    };
    assert_eq!(native_warning.validation.len(), 1);
    let patched = patch_config(&original, |config| {
        config["layer_change_gcode"] = json!("{ares_missing_variable}");
    });
    let path = temp_path("belt-custom-gcode-error.3mf");
    std::fs::write(&path, &patched).unwrap();
    let Some(native_error) = native_outcome(&path, 1) else {
        return;
    };
    assert!(
        native_error
            .stderr
            .starts_with("Failed to generate G-code for invalid custom G-code.")
    );
    let metadata = scene_metadata(&original);
    let (object_id, object_name) = scene_object_by_name(&metadata, "cube-plate-1.stl");
    let failure = slice_failure(&patched, 1);
    let failure_json: Value = serde_json::from_str(&failure.json()).unwrap();
    assert_eq!(
        failure_json,
        json!({
            "message": native_error.stderr,
            "warnings": [{
                "kind": "validation",
                "message": native_warning.validation[0],
                "target": {
                    "objectId": object_id,
                    "objectName": object_name,
                    "optionKey": "brim_type",
                },
            }],
        })
    );
}
