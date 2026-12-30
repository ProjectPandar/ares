//! S3a published process/printer overlay against real presets.

use serde_json::json;

use super::published_overlay_support::{
    CREALITY, fixture as real_fixture, material_entry, metadata, overlay_case,
};

#[test]
fn published_overlay_scalar_vectors_and_refusals_match_source() {
    let Some(fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    overlay_case(
        &fixture,
        json!({
            "layer_height": "0.2",
            "wiping_volumes_extruders": ["10", "20"],
            "post_process": ["existing-script"],
            "print_settings_id": "user process"
        }),
        json!({"machine_start_gcode": "G28 ; user", "retraction_length": ["0.8"]}),
        metadata(
            json!([
                "layer_height",
                "wiping_volumes_extruders",
                "post_process",
                "print_settings_id",
                "machine_start_gcode",
                "retraction_length"
            ]),
            json!([]),
            "layer_height = 0.28\nwiping_volumes_extruders = 140,150\npost_process = \"script-a\";\"script-b\"\nprint_settings_id = file process\nmachine_start_gcode = G28 ; from file\nretraction_length = 1.4\n",
            None,
        ),
    );
}

#[test]
fn published_overlay_extruder_keys_collapse_and_map_match_source() {
    let Some(fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    overlay_case(
        &fixture,
        json!({"layer_height": "0.2"}),
        json!({
            "nozzle_diameter": ["0.4"],
            "extruder_type": ["Direct Drive"],
            "printer_extruder_id": ["1"],
            "printer_extruder_variant": ["Direct Drive Standard"],
            "retraction_length": ["0.8"]
        }),
        metadata(
            json!(["retraction_length#0", "retraction_length#1"]),
            json!([]),
            "retraction_length = 1.2,1.3\n",
            Some(json!({
                "extruder_ids": [1, 2],
                "variants": ["Direct Drive Standard", "Direct Drive Standard"]
            })),
        ),
    );
}

#[test]
fn published_overlay_skips_material_keys_before_process_keys() {
    let Some(fixture) = real_fixture(CREALITY, &["Generic PLA @Creality"], vec![]) else {
        return;
    };
    let entry = material_entry!(
        0,
        "ZZZ",
        "NoSuch",
        "",
        "",
        json!(["filament_retraction_length"]),
        false,
        json!([]),
        true,
        "ZZZ",
        false,
        "",
    );
    overlay_case(
        &fixture,
        json!({}),
        json!({
            "nozzle_diameter": ["0.4"],
            "extruder_type": ["Direct Drive"],
            "printer_extruder_id": ["1"],
            "printer_extruder_variant": ["Direct Drive Standard"],
            "retraction_length": ["0.7"]
        }),
        metadata(
            json!(["retraction_length#0", "retraction_length#1"]),
            json!([entry]),
            "retraction_length = 0.8,0.9\nfilament_retraction_length = 0.9\n",
            Some(json!({
                "extruder_ids": [1, 2],
                "variants": ["Direct Drive Standard", "Direct Drive Standard"]
            })),
        ),
    );
}
