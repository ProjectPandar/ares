use ares_core::{PresetConfig, add_process_columns_for_new_tools};
use serde_json::{Value, json};
#[test]
fn process_columns_for_new_tools_match_upstream_parameter_utils_case() {
    let mut process: PresetConfig = serde_json::from_value(json!({
        "print_extruder_id": ["1", "1", "2", "2"],
        "print_extruder_variant": [
            "Direct Drive Standard",
            "Direct Drive High Flow",
            "Direct Drive Standard",
            "Direct Drive High Flow"
        ],
        "outer_wall_speed": ["100", "200", "110", "210"],
        "inner_wall_speed": ["50"]
    }))
    .unwrap();
    let printer: PresetConfig = serde_json::from_value(json!({
        "extruder_variant_list": [
            "Direct Drive Standard,Direct Drive High Flow",
            "Direct Drive Standard,Direct Drive High Flow",
            "Direct Drive Standard,Direct Drive High Flow"
        ]
    }))
    .unwrap();
    assert!(add_process_columns_for_new_tools(&mut process, &printer).unwrap());
    let value: Value = serde_json::to_value(&process).unwrap();
    assert_eq!(
        value["print_extruder_id"],
        json!(["1", "1", "2", "2", "3", "3"])
    );
    assert_eq!(
        value["print_extruder_variant"],
        json!([
            "Direct Drive Standard",
            "Direct Drive High Flow",
            "Direct Drive Standard",
            "Direct Drive High Flow",
            "Direct Drive Standard",
            "Direct Drive High Flow"
        ])
    );
    assert_eq!(
        value["outer_wall_speed"],
        json!(["100", "200", "110", "210", "100", "200"])
    );
    assert_eq!(value["inner_wall_speed"], json!(["50"]));
    assert!(!add_process_columns_for_new_tools(&mut process, &printer).unwrap());

    let mut shared: PresetConfig = serde_json::from_value(json!({
        "print_extruder_id": ["1"],
        "print_extruder_variant": ["Direct Drive Standard"],
        "outer_wall_speed": ["30"]
    }))
    .unwrap();
    let printer: PresetConfig = serde_json::from_value(json!({
        "extruder_variant_list": [
            "Direct Drive Standard",
            "Direct Drive Standard"
        ]
    }))
    .unwrap();
    assert!(!add_process_columns_for_new_tools(&mut shared, &printer).unwrap());
    let value: Value = serde_json::to_value(&shared).unwrap();
    assert_eq!(value["print_extruder_id"], json!(["1"]));
    assert_eq!(value["outer_wall_speed"], json!(["30"]));
}
