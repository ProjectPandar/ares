use ares_core::{ConfigOverrides, PresetCompareEdit, PresetRef};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "P1", "print_settings_id": "P1", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "layer_height": "0.2", "wall_loops": "2", "sparse_infill_density": "20%", "printer_model": "X"},
        {"type": "process", "name": "P2", "print_settings_id": "P2", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "layer_height": "0.25", "wall_loops": "3", "sparse_infill_density": "30%"},
        {"type": "process", "name": "P4", "print_settings_id": "P4", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "layer_height": "0.2", "wall_loops": "2", "sparse_infill_density": "20%", "printer_model": "Y"},
        {"type": "filament", "name": "F1", "filament_settings_id": ["F1"], "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "filament_type": ["PLA"], "filament_density": ["1.24"]},
        {"type": "filament", "name": "F2", "filament_settings_id": ["F2"], "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "filament_type": ["PETG"], "filament_density": ["1.27"]},
        {"type": "machine", "name": "M1", "printer_settings_id": "M1", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "extruder_colour": ["#FF0000"], "printable_height": "200", "nozzle_diameter": ["0.4"], "printer_extruder_variant": ["Direct Drive Standard"]},
        {"type": "machine", "name": "M2", "printer_settings_id": "M2", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "extruder_colour": ["#FF0000", "#00FF00"], "printable_height": "210", "nozzle_diameter": ["0.4", "0.4"], "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive Standard"]},
        {"type": "machine", "name": "M3", "printer_settings_id": "M3", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "SLA", "extruder_colour": ["#FF0000"], "printable_height": "200", "nozzle_diameter": ["0.4"], "printer_extruder_variant": ["Direct Drive Standard"]},
        {"type": "machine", "name": "M4", "printer_settings_id": "M4", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "printer_model": "Model A", "extruder_colour": ["#FF0000"], "printable_height": "200", "nozzle_diameter": ["0.4"], "printer_extruder_variant": ["Direct Drive Standard"]},
        {"type": "machine", "name": "M5", "printer_settings_id": "M5", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_technology": "FFF", "printer_model": "Model B", "extruder_colour": ["#FF0000"], "printable_height": "200", "nozzle_diameter": ["0.4"], "printer_extruder_variant": ["Direct Drive Standard"]}
    ]}]})
    .to_string()
}

fn refs<'a>(kind: &'a str, left: &'a str, right: &'a str) -> (PresetRef<'a>, PresetRef<'a>) {
    (
        PresetRef { kind, name: left },
        PresetRef { kind, name: right },
    )
}

#[test]
fn process_comparison_is_shallow_and_ordered_by_tab() {
    let input = catalog();
    let (left, right) = refs("process", "P1", "P2");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert_eq!(compared.message, None);
    let rows = serde_json::to_value(&compared.rows).unwrap();
    let keys: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        ["layer_height", "wall_loops", "sparse_infill_density"]
    );
    assert_eq!(rows[0]["old"], "0.2");
    assert_eq!(rows[0]["new"], "0.25");
    assert_eq!(rows[2]["old"], "20%");
    assert_eq!(rows[2]["new"], "30%");
}

#[test]
fn filament_comparison_is_deep_and_keeps_the_indexed_keys() {
    let input = catalog();
    let (left, right) = refs("filament", "F1", "F2");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert_eq!(compared.message, None);
    let rows = serde_json::to_value(&compared.rows).unwrap();
    let keys: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["filament_type#0", "filament_density#0"]);
    assert_eq!(rows[0]["old"], json!(["PLA"]));
    assert_eq!(rows[0]["new"], json!(["PETG"]));
}

#[test]
fn printer_comparison_puts_extruder_count_first_and_orders_the_rest_by_tab() {
    let input = catalog();
    let (left, right) = refs("machine", "M1", "M2");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    let rows = serde_json::to_value(&compared.rows).unwrap();
    let keys: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys[0], "extruders_count");
    assert_eq!(rows[0]["old"], "1");
    assert_eq!(rows[0]["new"], "2");
    let printable = keys
        .iter()
        .position(|key| *key == "printable_height")
        .unwrap();
    let nozzle = keys
        .iter()
        .position(|key| *key == "nozzle_diameter#1")
        .unwrap();
    assert!(printable < nozzle);
}

#[test]
fn comparison_reports_missing_presets_and_different_technology() {
    let input = catalog();
    let (left, right) = refs("process", "P1", "Missing");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert_eq!(compared.rows.len(), 0);
    assert_eq!(
        compared.message.as_deref(),
        Some("One of the presets does not exist")
    );

    let (left, right) = refs("machine", "M1", "M3");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert_eq!(compared.rows.len(), 0);
    assert_eq!(
        compared.message.as_deref(),
        Some("Compared presets has different printer technology")
    );

    let (left, right) = refs("process", "P1", "P1");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert_eq!(compared.rows.len(), 0);
    assert_eq!(compared.message, None);
}

#[test]
fn comparison_uses_unsaved_edits_of_the_selected_preset_on_either_side() {
    let input = catalog();
    let left_edits = ConfigOverrides::from_json(br#"{"wall_loops":"4"}"#).unwrap();
    let (left, right) = refs("process", "P1", "P2");
    let edited = PresetCompareEdit {
        name: "P1",
        edits: &left_edits,
    };
    let compared = ares_core::preset_compare(&input, left, right, Some(edited)).unwrap();
    let rows = serde_json::to_value(&compared.rows).unwrap();
    let walls = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "wall_loops")
        .unwrap();
    assert_eq!(walls["old"], "4");
    assert_eq!(walls["new"], "3");

    let right_edits = ConfigOverrides::from_json(br#"{"wall_loops":"5"}"#).unwrap();
    let edited = PresetCompareEdit {
        name: "P2",
        edits: &right_edits,
    };
    let compared = ares_core::preset_compare(&input, left, right, Some(edited)).unwrap();
    let rows = serde_json::to_value(&compared.rows).unwrap();
    let walls = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "wall_loops")
        .unwrap();
    assert_eq!(walls["old"], "2");
    assert_eq!(walls["new"], "5");
}

#[test]
fn comparison_is_different_when_only_unlisted_keys_differ() {
    let input = catalog();
    let (left, right) = refs("machine", "M4", "M5");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert!(compared.different);
    assert!(compared.rows.is_empty());
    assert_eq!(compared.message, None);

    let (left, right) = refs("machine", "M4", "M4");
    let compared = ares_core::preset_compare(&input, left, right, None).unwrap();
    assert!(!compared.different);
}

#[test]
fn transfer_options_copies_whole_values_and_resizes_printer_extruders() {
    let input = catalog();
    let empty = ConfigOverrides::from_json(b"{}").unwrap();
    let (source, destination) = refs("machine", "M2", "M1");
    let options = vec!["extruders_count".to_owned(), "printable_height".to_owned()];
    let config = ares_core::preset_transfer_options(
        &input,
        ares_core::PresetTransferOptions {
            source,
            source_overrides: &empty,
            destination,
            destination_overrides: &empty,
            options: &options,
        },
    )
    .unwrap();
    let value = serde_json::to_value(&config).unwrap();
    assert_eq!(value["printable_height"], "210");
    assert_eq!(value["nozzle_diameter"].as_array().unwrap().len(), 2);
    assert_eq!(value["extruder_colour"].as_array().unwrap().len(), 2);
}
