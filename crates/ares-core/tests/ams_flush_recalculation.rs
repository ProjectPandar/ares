//! `Sidebar::sync_ams_list`'s flush loop (`Plater.cpp:6469-6478`): new slots always, a changed
//! colour unless disabled, a changed support state only with `all`; each slot only its own
//! transitions.

use ares_core::{
    AmsSyncRequest, ConfigOverrides, GuiProfileSliceRequest, Placement, PresetCatalogHandle,
    ProfileSliceRequest, recalculate_flushing_volumes,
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

fn sync(
    catalog_json: &str,
    filaments: &[&str],
    colours: &[&str],
    matrix: &[f64],
    vector: &[f64],
    trays: Vec<Value>,
    preference: &str,
) -> ares_core::FlushData {
    let mut tray_map = serde_json::Map::new();
    for (index, value) in trays.into_iter().enumerate() {
        tray_map.insert((65536 + index as i32).to_string(), value);
    }
    let request: AmsSyncRequest = serde_json::from_value(json!({
        "printer": "Acme SM",
        "process": "Standard",
        "installed_filaments": ["Acme PLA", "Acme PETG", "Acme Support"],
        "state": state(filaments, colours, matrix, vector),
        "mode": {"kind": "overwrite"},
        "auto_calculate_flush": preference,
        "trays": tray_map
    }))
    .unwrap();
    let handle = PresetCatalogHandle::from_json(catalog_json).unwrap();
    let result = handle.sync_ams_list(&request).unwrap();
    ares_core::FlushData {
        flush_volumes_matrix: result.state.slots.flush_volumes_matrix,
        flush_volumes_vector: result.state.slots.flush_volumes_vector,
        flush_multiplier: result.state.slots.flush_multiplier,
    }
}

fn auto_matrix(
    catalog_json: &str,
    filaments: &[&str],
    colours: &[&str],
    vector: &[f64],
    matrix: &[f64],
) -> Vec<f64> {
    let selection = json!({
        "machine": "Acme SM",
        "process": "Standard",
        "filaments": filaments
    })
    .to_string();
    let tokens = |values: &[f64]| {
        values
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
    };
    let overrides = ConfigOverrides::from_json(
        json!({
            "filament_colour": colours,
            "filament_multi_colour": colours,
            "filament_colour_type": vec!["1"; colours.len()],
            "flush_multiplier": ["0.3"],
            "flush_volumes_vector": tokens(vector),
            "flush_volumes_matrix": tokens(matrix)
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "selection.stl",
        catalog_json,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    recalculate_flushing_volumes(request, None)
        .unwrap()
        .flush_volumes_matrix
}

fn touches(cell: usize, count: usize, slot: usize) -> bool {
    cell / count == slot || cell % count == slot
}

const HAND: [f64; 9] = [0.0, 111.0, 112.0, 113.0, 0.0, 115.0, 116.0, 117.0, 0.0];
const VECTOR: [f64; 6] = [140.0; 6];

#[test]
fn a_new_slot_is_recalculated_even_with_the_preference_disabled() {
    let catalog = catalog().to_string();
    let vector = [140.0, 140.0];
    let result = sync(
        &catalog,
        &["Acme PLA"],
        &["#CF3020"],
        &[0.0],
        &vector,
        vec![
            tray("0", "PLA", "PLA", "#CF3020", true),
            tray("1", "PLA", "PLA", "#307CC0", true),
        ],
        "disabled",
    );
    let expected = auto_matrix(
        &catalog,
        &["Acme PLA", "Acme PLA"],
        &["#CF3020", "#307CC0"],
        &[140.0, 140.0, 140.0, 140.0],
        &[0.0, 0.0, 0.0, 0.0],
    );
    assert_eq!(result.flush_volumes_matrix, expected);
}

#[test]
fn a_changed_colour_recalculates_its_slot_only_for_colour_change_and_all() {
    let catalog = catalog().to_string();
    let filaments = ["Acme PLA", "Acme PLA", "Acme PLA"];
    let colours = ["#CF3020", "#307CC0", "#00C1AE"];
    let trays = || {
        vec![
            tray("0", "PLA", "PLA", "#123456", true),
            tray("1", "PLA", "PLA", "#307CC0", false),
            tray("2", "PLA", "PLA", "#00C1AE", false),
        ]
    };
    let expected = auto_matrix(
        &catalog,
        &filaments,
        &["#123456", "#307CC0", "#00C1AE"],
        &VECTOR,
        &HAND,
    );
    for preference in ["color change", "all"] {
        let result = sync(
            &catalog,
            &filaments,
            &colours,
            &HAND,
            &VECTOR,
            trays(),
            preference,
        );
        for cell in 0..9 {
            let expected = if touches(cell, 3, 0) {
                expected[cell]
            } else {
                HAND[cell]
            };
            assert_eq!(
                result.flush_volumes_matrix[cell], expected,
                "{preference} cell {cell}"
            );
        }
    }
    let result = sync(
        &catalog,
        &filaments,
        &colours,
        &HAND,
        &VECTOR,
        trays(),
        "disabled",
    );
    assert_eq!(result.flush_volumes_matrix, HAND);
}

#[test]
fn a_changed_support_state_recalculates_its_slot_only_with_all() {
    let catalog = catalog().to_string();
    let filaments = ["Acme PLA", "Acme PLA", "Acme PETG"];
    let colours = ["#CF3020", "#307CC0", "#00C1AE"];
    let trays = || {
        vec![
            tray("0", "PLA", "PLA", "#CF3020", false),
            tray("1", "SUP", "PLA", "#307CC0", true),
            tray("2", "PETG", "PETG", "#00C1AE", false),
        ]
    };
    let after = ["Acme PLA", "Acme Support", "Acme PETG"];
    let expected = auto_matrix(&catalog, &after, &colours, &VECTOR, &HAND);
    let result = sync(
        &catalog,
        &filaments,
        &colours,
        &HAND,
        &VECTOR,
        trays(),
        "all",
    );
    for cell in 0..9 {
        let expected = if touches(cell, 3, 1) {
            expected[cell]
        } else {
            HAND[cell]
        };
        assert_eq!(
            result.flush_volumes_matrix[cell], expected,
            "all cell {cell}"
        );
    }
    for preference in ["color change", "disabled"] {
        let result = sync(
            &catalog,
            &filaments,
            &colours,
            &HAND,
            &VECTOR,
            trays(),
            preference,
        );
        assert_eq!(result.flush_volumes_matrix, HAND, "{preference}");
    }
}
