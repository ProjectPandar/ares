//! S3 published overlay parity against the source-cut `PresetBundle` loader.

use super::published_overlay_support::*;
use serde_json::json;

#[test]
fn published_overlay_scalar_vectors_and_refusals_match_source() {
    let process = json!({"layer_height": "0.2", "wiping_volumes_extruders": ["10", "20"], "post_process": ["existing-script"], "print_settings_id": "user process"});
    let printer = json!({"machine_start_gcode": "G28 ; user", "retraction_length": ["0.8"]});
    overlay_case(
        single_receiver(process, printer),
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
    let one = single_receiver(
        json!({"layer_height": "0.2"}),
        json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "printer_extruder_id": ["1"], "printer_extruder_variant": ["Direct Drive Standard"], "retraction_length": ["0.8"]}),
    );
    overlay_case(
        one,
        metadata(
            json!(["retraction_length#0", "retraction_length#1"]),
            json!([]),
            "retraction_length = 1.2,1.3\n",
            Some(
                json!({"extruder_ids": [1, 2], "variants": ["Direct Drive Standard", "Direct Drive Standard"]}),
            ),
        ),
    );
    let two_records = vec![
        record(
            "My PLA",
            "GFL99",
            true,
            json!({"filament_type": ["PLA"], "filament_vendor": ["Generic"], "filament_colour": ["#FF0000"]}),
        ),
        record(
            "My PETG",
            "GFT99",
            true,
            json!({"filament_type": ["PETG"], "filament_vendor": ["Generic"], "filament_colour": ["#00FF00"]}),
        ),
    ];
    let two = receiver(
        json!({"layer_height": "0.2"}),
        json!({
            "nozzle_diameter": ["0.4", "0.4"],
            "extruder_type": ["Direct Drive", "Direct Drive"],
            "printer_extruder_id": ["1", "2"],
            "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive Standard"],
            "retraction_length": ["0.8", "0.9"]
        }),
        two_records,
        &["My PLA", "My PETG"],
        base_project(&["My PLA", "My PETG"]),
    );
    overlay_case(
        two.clone(),
        metadata(
            json!(["retraction_length#0", "retraction_length#1"]),
            json!([]),
            "retraction_length = 1.2,1.3\n",
            Some(
                json!({"extruder_ids": [1, 2], "variants": ["Direct Drive Standard", "Direct Drive Standard"]}),
            ),
        ),
    );
    overlay_case(
        two,
        metadata(
            json!(["retraction_length#0", "retraction_length#1"]),
            json!([]),
            "retraction_length = 1.2,1.3\n",
            None,
        ),
    );
}
