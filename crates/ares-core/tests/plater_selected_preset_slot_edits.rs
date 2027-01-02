use std::io::{Cursor, Read};

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GuiProfileSliceRequest, Placement, PlaterSession,
    ProfileSliceRequest,
};
use serde_json::{Value, json};
use zip::ZipArchive;

const CUBE: &[u8] = include_bytes!("../../../tests/parity/cube10.stl");

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme MM", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Acme MM", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Acme MM", "from": "system", "instantiation": "true",
                "printer_model": "Acme MM", "printer_variant": "0.4",
                "single_extruder_multi_material": "1", "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "Standard", "from": "system", "instantiation": "true"
            },
            "pla.json": {
                "type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true"
            }
        }
    }], "imports": []})
    .to_string()
}

fn saved_settings(archive: Vec<u8>) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    serde_json::from_value::<Vec<String>>(value.clone())
        .unwrap()
        .iter()
        .map(|value| value.parse().unwrap())
        .collect()
}

// The plater slice replays the session's slot edits over the selected presets, so Save Project and
// the flushing volumes dialog, which compose the project the same way, follow them too.
#[tokio::test]
async fn slot_edits_reach_save_project_and_the_dialog_over_explicitly_selected_presets() {
    let catalog = catalog();
    let selection = json!({"machine": "Acme MM", "process": "Standard",
        "filaments": ["Acme PLA", "Acme PLA"]})
    .to_string();
    let overrides = ConfigOverrides::from_json(
        br##"{"filament_colour":["#CF3020","#307CC0"],
              "flush_volumes_matrix":["0","300","400","0"],
              "flush_multiplier":["0.5"]}"##,
    )
    .unwrap();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::Center,
    });
    // One STL opens through the model-file profile path.
    let loaded = ares_core::read_model_file("cube10.stl", CUBE).unwrap();
    let mut session = PlaterSession::load_loaded_model_with_profiles(&loaded, request).unwrap();
    assert_eq!(
        session
            .flushing_volumes_with_profiles(request)
            .unwrap()
            .nozzles[0]
            .matrix,
        [0.0, 300.0, 400.0, 0.0]
    );

    session
        .edit_filament_slots(FilamentSlotEdit::Flush {
            matrices: vec![vec![0.0, 150.0, 160.0, 0.0]],
            multipliers: vec![2.0],
        })
        .unwrap();
    let dialog = session.flushing_volumes_with_profiles(request).unwrap();
    assert_eq!(dialog.nozzles[0].matrix, [0.0, 150.0, 160.0, 0.0]);
    assert_eq!(dialog.stored.flush_multiplier, [2.0]);
    let settings = saved_settings(session.save_project_with_profiles(request).unwrap());
    assert_eq!(
        numbers(&settings["flush_volumes_matrix"]),
        [0.0, 150.0, 160.0, 0.0]
    );

    session
        .edit_filament_slots(FilamentSlotEdit::Colour {
            slot: 2,
            colours: vec!["#00C1AE".into()],
            gradient: false,
        })
        .unwrap();
    let settings = saved_settings(session.save_project_with_profiles(request).unwrap());
    assert_eq!(settings["filament_colour"], json!(["#CF3020", "#00C1AE"]));
    let dialog = session.flushing_volumes_with_profiles(request).unwrap();
    assert_eq!(dialog.colours, ["#CF3020", "#00C1AE"]);
}
