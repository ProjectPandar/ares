use ares_core::{ConfigOverrides, process_config, process_dirty_options, process_save_as};
use serde_json::{Value, json};

fn catalog() -> Value {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "Root", "print_settings_id": "Root", "version": "2.5.0.0", "layer_height": "0.2"},
        {"type": "process", "name": "Derived", "print_settings_id": "Derived", "version": "2.5.0.0", "inherits": "Root", "wall_loops": "3"},
        {"type": "process", "name": "Unavailable", "print_settings_id": "Unavailable", "version": "2.5.0.0", "inherits": "Not installed"}
    ]}]})
}

#[test]
fn derived_process_save_preserves_existing_differences_and_the_resolved_parent() {
    let mut catalog = catalog();
    let input = catalog.to_string();
    let original = serde_json::to_value(process_config(&input, "Derived").unwrap()).unwrap();
    assert_eq!(original["layer_height"], "0.2");
    let equivalent = ConfigOverrides::from_json(br#"{"layer_height": "0.2000"}"#).unwrap();
    assert!(
        process_dirty_options(&input, "Derived", &equivalent)
            .unwrap()
            .is_empty()
    );

    let edits = ConfigOverrides::from_json(br#"{"layer_height": "0.3"}"#).unwrap();
    let bytes = process_save_as(&input, "Derived", "Copy", &edits).unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["inherits"], "Root");
    assert_eq!(saved["print_settings_id"], "Copy");
    assert_eq!(saved["from"], "User");
    assert_eq!(saved["wall_loops"], "3");
    for key in ["print_extruder_id", "print_extruder_variant"] {
        assert_eq!(saved[key], original[key]);
    }
    catalog["imports"][0]["profiles"]
        .as_array_mut()
        .unwrap()
        .push(saved);
    let reread =
        serde_json::to_value(process_config(&catalog.to_string(), "Copy").unwrap()).unwrap();
    assert_eq!(reread["wall_loops"], "3");
    assert_eq!(reread["layer_height"], "0.3");
}

#[test]
fn save_as_rejects_invalid_and_unavailable_names_and_non_process_edits() {
    let input = catalog().to_string();
    for name in [
        "",
        " Root",
        "Root ",
        "Root",
        "Unavailable",
        "COM1.json",
        "bad\nname",
        "Copy (modified)",
        "a/b",
        &"a".repeat(151),
        &"é".repeat(116),
    ] {
        assert!(
            process_save_as(&input, "Root", name, &ConfigOverrides::default()).is_err(),
            "{name:?}"
        );
    }
    let printer_edit = ConfigOverrides::from_json(br#"{"machine_start_gcode":"G28"}"#).unwrap();
    assert!(process_save_as(&input, "Root", "Copy", &printer_edit).is_err());
}

#[test]
fn generic_editor_handles_printer_and_filament_presets() {
    let input = json!({"vendors": [], "imports": [{"profiles": [
        {"type": "machine", "name": "Printer", "printer_settings_id": "Printer", "version": "2.5.0.0", "nozzle_diameter": ["0.4"], "machine_start_gcode": "G28"},
        {"type": "filament", "name": "Filament", "filament_settings_id": "Filament", "version": "2.5.0.0", "filament_type": ["PLA"], "nozzle_temperature": ["200"]}
    ]}]})
    .to_string();
    assert!(ares_core::preset_name_taken(&input, "machine", "Printer").unwrap());
    assert!(!ares_core::preset_name_taken(&input, "filament", "Printer").unwrap());
    let printer =
        serde_json::to_value(ares_core::preset_config(&input, "machine", "Printer").unwrap())
            .unwrap();
    assert_eq!(printer["machine_start_gcode"], "G28");
    let filament =
        serde_json::to_value(ares_core::preset_config(&input, "filament", "Filament").unwrap())
            .unwrap();
    assert_eq!(filament["nozzle_temperature"][0], "200");
    let edits = ConfigOverrides::from_json(br#"{"machine_start_gcode":"G29"}"#).unwrap();
    assert_eq!(
        ares_core::preset_dirty_options(&input, "machine", "Printer", &edits).unwrap(),
        ["machine_start_gcode"]
    );
    let bytes =
        ares_core::preset_save_as(&input, "machine", "Printer", "Printer Copy", &edits).unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["type"], "machine");
    assert_eq!(saved["printer_settings_id"], "Printer Copy");
    assert_eq!(saved["machine_start_gcode"], "G29");
    let filament_edits = ConfigOverrides::from_json(br#"{"filament_type":["PETG"]}"#).unwrap();
    let bytes = ares_core::preset_save_as(
        &input,
        "filament",
        "Filament",
        "Filament Copy",
        &filament_edits,
    )
    .unwrap();
    let saved: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["type"], "filament");
    assert_eq!(saved["filament_settings_id"], json!(["Filament Copy"]));
    assert_eq!(saved["filament_type"][0], "PETG");
}
