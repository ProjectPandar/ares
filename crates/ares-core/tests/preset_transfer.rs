use ares_core::{ConfigOverrides, PresetRef};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors": [], "imports": [{"profiles": [
        {"type": "process", "name": "P1", "print_settings_id": "P1", "version": "2.5.5.0", "from": "User", "inherits": "", "layer_height": "0.2", "wall_loops": "2", "printer_model": "X"},
        {"type": "process", "name": "P2", "print_settings_id": "P2", "version": "2.5.5.0", "from": "User", "inherits": "", "layer_height": "0.25", "wall_loops": "3"},
        {"type": "filament", "name": "F PLA", "filament_settings_id": ["F PLA"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_type": ["PLA"], "filament_density": ["1.24"]},
        {"type": "filament", "name": "F PETG", "filament_settings_id": ["F PETG"], "version": "2.5.5.0", "from": "User", "inherits": "", "filament_type": ["PETG"], "filament_density": ["1.27"]},
        {"type": "machine", "name": "M1", "printer_settings_id": "M1", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_extruder_variant": ["Direct Drive Standard"], "nozzle_diameter": ["0.4", "0.4"]},
        {"type": "machine", "name": "M2", "printer_settings_id": "M2", "version": "2.5.5.0", "from": "User", "inherits": "", "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive Standard"], "nozzle_diameter": ["0.4", "0.4"]}
    ]}]})
    .to_string()
}

#[test]
fn dirty_rows_have_old_new_values_and_hide_searchless_keys() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let rows = ares_core::preset_change_rows(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
    )
    .unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.key.as_str(),
                row.old_value.as_str(),
                row.new_value.as_str()
            ))
            .collect::<Vec<_>>(),
        [("layer_height", "0.2", "0.3"), ("wall_loops", "2", "4")]
    );
}

#[test]
fn transfer_keeps_only_ticked_options_on_the_target() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let selected = vec!["layer_height".to_owned()];
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        "P2",
        Some(&selected),
    )
    .unwrap();
    assert!(result.transferable);
    let target = serde_json::to_value(&result.config).unwrap();
    assert_eq!(target["layer_height"], "0.3");
    assert_eq!(target["wall_loops"], "3");
}

#[test]
fn save_puts_unticked_options_back_to_the_old_value() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"layer_height":"0.3","wall_loops":"4"}"#).unwrap();
    let selected = vec!["layer_height".to_owned()];
    let config = ares_core::preset_saved_config(
        &input,
        PresetRef {
            kind: "process",
            name: "P1",
        },
        &edits,
        &selected,
    )
    .unwrap();
    let saved = serde_json::to_value(&config).unwrap();
    assert_eq!(saved["layer_height"], "0.3");
    assert_eq!(saved["wall_loops"], "2");
}

#[test]
fn filament_type_change_disables_transfer_and_printer_variants_drop_indexed_rows() {
    let input = catalog();
    let edits = ConfigOverrides::from_json(br#"{"filament_type":["PETG"]}"#).unwrap();
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "filament",
            name: "F PLA",
        },
        &edits,
        "F PETG",
        None,
    )
    .unwrap();
    assert!(!result.transferable);
    let edits = ConfigOverrides::from_json(br#"{"nozzle_diameter":["0.4","0.4"]}"#).unwrap();
    let result = ares_core::preset_transfer(
        &input,
        PresetRef {
            kind: "machine",
            name: "M1",
        },
        &edits,
        "M2",
        None,
    )
    .unwrap();
    assert!(result.transferable);
    assert!(result.no_transfer_variant);
}
