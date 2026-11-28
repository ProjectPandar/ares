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
