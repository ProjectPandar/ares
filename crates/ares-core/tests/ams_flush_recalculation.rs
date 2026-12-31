//! `Sidebar::sync_ams_list`'s flush loop (`Plater.cpp:6469-6478`): new slots always, a changed
//! colour unless disabled, a changed support state only with `all`; each slot only its own
//! transitions. The table covers every preference for every row of the flush trigger table that
//! the AMS sync owns.

use ares_core::{
    AmsSyncProject, AmsSyncRequest, AmsSyncResult, AutoCalculateFlush, PresetCatalogHandle,
};
use serde_json::{Value, json};

fn catalog() -> Value {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "version": "02.05.00.00",
            "machine_model_list": [{"name": "Acme SM", "sub_path": "model.json"}],
            "machine_list": [{"name": "Acme SM", "sub_path": "printer.json"}],
            "process_list": [{"name": "Standard", "sub_path": "process.json"}],
            "filament_list": [
                {"name": "Acme PLA", "sub_path": "pla.json"},
                {"name": "Acme PETG", "sub_path": "petg.json"},
                {"name": "Acme Support", "sub_path": "support.json"}
            ]
        },
        "files": {
            "model.json": {"type": "machine_model", "name": "Acme SM", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "model_id": "Acme SM",
                "nozzle_diameter": "0.4", "machine_tech": "FFF", "family": "Acme"},
            "printer.json": {"type": "machine", "name": "Acme SM", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "printer_technology": "FFF",
                "printer_model": "Acme SM", "printer_variant": "0.4",
                "nozzle_diameter": ["0.4"], "single_extruder_multi_material": "1"},
            "process.json": {"type": "process", "name": "Standard", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "layer_height": "0.2"},
            "pla.json": {"type": "filament", "name": "Acme PLA", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "filament_id": "PLA",
                "filament_type": ["PLA"], "filament_diameter": ["1.75"],
                "filament_is_support": ["0"]},
            "petg.json": {"type": "filament", "name": "Acme PETG", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "filament_id": "PETG",
                "filament_type": ["PETG"], "filament_diameter": ["1.75"],
                "filament_is_support": ["0"]},
            "support.json": {"type": "filament", "name": "Acme Support", "from": "system",
                "instantiation": "true", "version": "02.05.00.00", "filament_id": "SUP",
                "filament_type": ["PLA"], "filament_diameter": ["1.75"],
                "filament_is_support": ["1"]}
        }
    }], "imports": []})
}

fn tray(key: &str, filament_id: &str, filament_type: &str, colour: &str, changed: bool) -> Value {
    json!({
        "filament_id": filament_id,
        "tag_uid": key,
        "ams_id": "0",
        "slot_id": key,
        "filament_type": filament_type,
        "tray_name": format!("A{key}"),
        "filament_colour": colour,
        "filament_colour_type": "1",
        "filament_multi_colour": [],
        "filament_exist": true,
        "filament_slot_placeholder": false,
        "filament_is_support": false,
        "filament_changed": changed
    })
}

fn state(filaments: &[&str], colours: &[&str], matrix: &[f64], vector: &[f64]) -> Value {
    let count = filaments.len();
    json!({
        "filaments": filaments,
        "filament_colour": colours,
        "filament_multi_colour": colours,
        "filament_colour_type": vec!["1"; count],
        "filament_map": vec![1; count],
        "filament_nozzle_map": vec![0; count],
        "filament_volume_map": vec![0; count],
        "flush_multiplier": [0.3],
        "flush_volumes_vector": vector,
        "flush_volumes_matrix": matrix,
        "support_filament": 0,
        "support_interface_filament": 0
    })
}

fn request(state: Value, trays: Vec<Value>, preference: &str) -> Value {
    let mut tray_map = serde_json::Map::new();
    for (index, value) in trays.into_iter().enumerate() {
        tray_map.insert((65536 + index as i32).to_string(), value);
    }
    json!({
        "printer": "Acme SM",
        "process": "Standard",
        "installed_filaments": ["Acme PLA", "Acme PETG", "Acme Support"],
        "state": state,
        "mode": {"kind": "overwrite"},
        "auto_calculate_flush": preference,
        "trays": tray_map
    })
}

fn sync(catalog_json: &str, request: Value) -> AmsSyncResult {
    let request: AmsSyncRequest = serde_json::from_value(request).unwrap();
    let handle = PresetCatalogHandle::from_json(catalog_json).unwrap();
    handle.sync_ams_list(&request).unwrap()
}

fn hub_sync(catalog_json: &str, project: Value, hub: Value) -> AmsSyncResult {
    let project: AmsSyncProject = serde_json::from_value(project).unwrap();
    let handle = PresetCatalogHandle::from_json(catalog_json).unwrap();
    handle
        .sync_hub_ams_list(hub.to_string().as_bytes(), project)
        .unwrap()
}

const HAND: [f64; 9] = [0.0, 111.0, 112.0, 113.0, 0.0, 115.0, 116.0, 117.0, 0.0];
const VECTOR: [f64; 6] = [140.0; 6];

#[derive(Clone, Copy)]
enum Row {
    NewSlot,
    Colour,
    Support,
}

#[test]
fn the_ams_flush_preference_table() {
    let catalog = catalog().to_string();
    let cases = [
        (Row::NewSlot, "disabled", [true, true, true]),
        (Row::NewSlot, "color change", [true, true, true]),
        (Row::NewSlot, "all", [true, true, true]),
        (Row::Colour, "disabled", [false, false, false]),
        (Row::Colour, "color change", [true, false, false]),
        (Row::Colour, "all", [true, false, false]),
        (Row::Support, "disabled", [false, false, false]),
        (Row::Support, "color change", [false, false, false]),
        (Row::Support, "all", [false, true, false]),
    ];
    for (row, preference, _recalculated) in cases {
        let (result, expected_matrix) = match row {
            Row::NewSlot => (
                sync(
                    &catalog,
                    request(
                        state(&["Acme PLA"], &["#CF3020"], &[0.0], &[140.0, 140.0]),
                        vec![
                            tray("0", "PLA", "PLA", "#CF3020", true),
                            tray("1", "PLA", "PLA", "#307CC0", true),
                        ],
                        preference,
                    ),
                ),
                vec![0.0, 280.0, 280.0, 0.0],
            ),
            Row::Colour => (
                sync(
                    &catalog,
                    request(
                        state(
                            &["Acme PLA", "Acme PLA", "Acme PLA"],
                            &["#CF3020", "#307CC0", "#00C1AE"],
                            &HAND,
                            &VECTOR,
                        ),
                        vec![
                            tray("0", "PLA", "PLA", "#123456", true),
                            tray("1", "PLA", "PLA", "#307CC0", false),
                            tray("2", "PLA", "PLA", "#00C1AE", false),
                        ],
                        preference,
                    ),
                ),
                HAND.to_vec(),
            ),
            Row::Support => (
                sync(
                    &catalog,
                    request(
                        state(
                            &["Acme PLA", "Acme PLA", "Acme PETG"],
                            &["#CF3020", "#307CC0", "#00C1AE"],
                            &HAND,
                            &VECTOR,
                        ),
                        vec![
                            tray("0", "PLA", "PLA", "#CF3020", false),
                            tray("1", "SUP", "PLA", "#307CC0", true),
                            tray("2", "PETG", "PETG", "#00C1AE", false),
                        ],
                        preference,
                    ),
                ),
                HAND.to_vec(),
            ),
        };
        let expected_slots: Vec<usize> = match row {
            Row::NewSlot => vec![1],
            Row::Colour => {
                if preference == "disabled" {
                    Vec::new()
                } else {
                    vec![0]
                }
            }
            Row::Support => {
                if preference == "all" {
                    vec![1]
                } else {
                    Vec::new()
                }
            }
        };
        assert_eq!(
            result.flush_recalculation_slots,
            expected_slots,
            "{preference} {}",
            match row {
                Row::NewSlot => "new slot",
                Row::Colour => "colour",
                Row::Support => "support",
            }
        );
        assert_eq!(
            result.state.slots.flush_volumes_matrix, expected_matrix,
            "{preference} matrix stays the release-line value"
        );
    }
}

#[test]
fn hub_ams_sync_passes_the_preference_through() {
    let catalog = catalog().to_string();
    let project = |preference: AutoCalculateFlush| {
        json!({
            "printer": "Acme SM",
            "process": "Standard",
            "installed_filaments": ["Acme PLA", "Acme PETG", "Acme Support"],
            "state": state(
                &["Acme PLA", "Acme PLA"],
                &["#111111", "#222222"],
                &[0.0, 111.0, 222.0, 0.0],
                &[140.0; 4]
            ),
            "mode": {"kind": "overwrite"},
            "auto_calculate_flush": preference
        })
    };
    let hub = json!({"materials": {"ams_units": [{"unit_id": "0", "toolhead": "R", "trays": [
        {"tray_id": "0", "type": "PLA", "color": "CF3020", "multi_color": ["CF3020"],
            "filament_id": "PLA", "exists": true},
        {"tray_id": "1", "type": "PLA", "color": "307CC0", "multi_color": ["307CC0"],
            "filament_id": "PLA", "exists": true}
    ]}], "external_spools": []}});
    let disabled = hub_sync(&catalog, project(AutoCalculateFlush::Disabled), hub.clone());
    assert!(disabled.flush_recalculation_slots.is_empty());
    assert_eq!(
        disabled.state.slots.flush_volumes_matrix,
        [0.0, 111.0, 222.0, 0.0]
    );
    let all = hub_sync(&catalog, project(AutoCalculateFlush::All), hub);
    assert_eq!(all.flush_recalculation_slots, [0, 1]);
    assert_eq!(
        all.state.slots.flush_volumes_matrix,
        [0.0, 111.0, 222.0, 0.0]
    );
}
