//! S3 published material overlay parity against the source-cut `PresetBundle` loader.

use super::published_overlay_support::*;
use serde_json::json;

#[test]
fn published_overlay_materials_match_source() {
    let full_material = json!([{
        "material": {
            "filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "GFL99",
            "setting_id": "", "name": "Generic PLA"
        },
        "slot": 0, "keys": [], "full": true, "full_keys": ["filament_retraction_length"],
        "publish_type": true, "type": "PLA", "publish_color": true, "color": "#00FF00"
    }]);
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        ),
        metadata(
            json!([]),
            full_material,
            "filament_retraction_length = 0.9\nfilament_colour = #00FF00\n",
            None,
        ),
    );
    let partial_match = json!([{
        "material": {
            "filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "",
            "setting_id": "", "name": ""
        },
        "slot": 0, "keys": ["filament_retraction_length"], "full": false, "full_keys": [],
        "publish_type": true, "type": "PLA", "publish_color": false, "color": ""
    }]);
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        ),
        metadata(
            json!([]),
            partial_match.clone(),
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );
    let abs_record = record(
        "My ABS",
        "GFA00",
        true,
        json!({"filament_type": ["ABS"], "filament_vendor": ["Generic"], "filament_colour": ["#0000FF"]}),
    );
    let with_abs = receiver(
        json!({"layer_height": "0.2"}),
        json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        vec![
            record(
                "My PLA",
                "GFL99",
                false,
                json!({"filament_type": ["PLA"], "filament_vendor": ["Generic"], "filament_colour": ["#FF0000"]}),
            ),
            abs_record,
        ],
        &["My PLA"],
        base_project(&["My PLA"]),
    );
    let abs_entry = json!([{
        "material": {
            "filament_type": "ABS", "filament_vendor": "Generic", "filament_id": "",
            "setting_id": "", "name": ""
        },
        "slot": 0, "keys": ["filament_retraction_length"], "full": false, "full_keys": [],
        "publish_type": true, "type": "ABS", "publish_color": false, "color": ""
    }]);
    overlay_case(
        with_abs.clone(),
        metadata(
            json!([]),
            abs_entry.clone(),
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        ),
        metadata(
            json!([]),
            abs_entry,
            "filament_retraction_length = 0.9\n",
            None,
        ),
    );
    let colour_only = json!([{
        "material": {
            "filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "",
            "setting_id": "", "name": ""
        },
        "slot": 0, "keys": [], "full": false, "full_keys": [],
        "publish_type": false, "type": "", "publish_color": true, "color": "#123456"
    }]);
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        ),
        metadata(json!([]), colour_only, "filament_colour = #123456\n", None),
    );
}

#[test]
fn published_overlay_slots_capacity_and_mixed_move_match_source() {
    let beyond_nozzles = json!([
        {"material": {"filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "", "setting_id": "", "name": ""}, "slot": 0, "keys": [], "full": false, "full_keys": [], "publish_type": false, "type": "", "publish_color": true, "color": "#111111"},
        {"material": {"filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "", "setting_id": "", "name": ""}, "slot": 1, "keys": [], "full": false, "full_keys": [], "publish_type": false, "type": "", "publish_color": true, "color": "#222222"}
    ]);
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "0"}),
        ),
        metadata(
            json!([]),
            beyond_nozzles,
            "filament_colour = #111111;#222222\n",
            None,
        ),
    );
    let mixed = json!([{
        "material": {"filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "", "setting_id": "", "name": ""}, "slot": 1,
        "keys": ["filament_is_mixed", "filament_mixed_components"],
        "full": false, "full_keys": [], "publish_type": false, "type": "",
        "publish_color": true, "color": "#333333"
    }]);
    let two_records = vec![
        record(
            "My PLA",
            "GFL99",
            false,
            json!({"filament_type": ["PLA"], "filament_vendor": ["Generic"], "filament_colour": ["#FF0000"]}),
        ),
        record(
            "My PETG",
            "GFT99",
            false,
            json!({"filament_type": ["PETG"], "filament_vendor": ["Generic"], "filament_colour": ["#00FF00"]}),
        ),
    ];
    let mixed_receiver = receiver(
        json!({"layer_height": "0.2"}),
        json!({"nozzle_diameter": ["0.4", "0.4"], "extruder_type": ["Direct Drive", "Direct Drive"]}),
        two_records,
        &["My PLA", "My PETG"],
        base_project(&["My PLA", "My PETG"]),
    );
    overlay_case(
        mixed_receiver,
        metadata(
            json!([]),
            mixed,
            "filament_is_mixed = 0,1\nfilament_mixed_components = ;\"1,2\";\nfilament_colour = #FF0000;#00FF00;#333333\n",
            None,
        ),
    );
    let many = (0..33).map(|slot| json!({
        "material": {"filament_type": "PLA", "filament_vendor": "Generic", "filament_id": "", "setting_id": "", "name": ""},
        "slot": slot, "keys": [], "full": false, "full_keys": [], "publish_type": false, "type": "",
        "publish_color": true, "color": "#444444"
    })).collect::<Vec<_>>();
    let mut colours = vec!["#444444".to_owned(); 33];
    overlay_case(
        single_receiver(
            json!({"layer_height": "0.2"}),
            json!({"nozzle_diameter": ["0.4"], "extruder_type": ["Direct Drive"], "single_extruder_multi_material": "1"}),
        ),
        metadata(
            json!([]),
            json!(many),
            &format!(
                "filament_colour = {}\n",
                colours.drain(..).collect::<Vec<_>>().join(";")
            ),
            None,
        ),
    );
}
