use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, PlaterSession,
    ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::json;

use super::{colour, edit_settings, matrix, saved_settings};

const TWO_SLOTS: &[u8] =
    include_bytes!("../../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system",
                "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon",
                "printer_variant": "0.4", "single_extruder_multi_material": "1",
                "nozzle_diameter": [0.4], "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system",
                "instantiation": "true", "enable_prime_tower": "0"
            },
            "pla.json": {
                "type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true"
            }
        }
    }], "imports": []})
    .to_string()
}

fn gcode_value(gcode: &[u8], key: &str) -> Option<String> {
    let marker = format!("; {key} = ");
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(&marker).map(str::to_owned))
}

async fn sliced(session: &mut PlaterSession, request: ProfileSliceRequest<'_>) -> Vec<u8> {
    let metadata = GenerationMetadata::default();
    slice_plater_with_profiles(session, request, false, metadata, SlicerContext::new(0))
        .await
        .unwrap()
        .gcode
}

fn flush(gcode: &[u8]) -> Vec<f64> {
    let line = gcode_value(gcode, "flush_volumes_matrix").unwrap();
    line.split(',')
        .map(|value| value.parse().unwrap())
        .collect()
}

#[tokio::test]
async fn a_recolour_replayed_over_the_selected_presets_reaches_the_gcode_and_saved_project() {
    let project = edit_settings(TWO_SLOTS, |settings| {
        settings["filament_settings_id"] = json!(["Acme PLA", "Acme PLA"]);
        settings["inherits_group"] = json!(["", "", "", ""]);
        settings["enable_prime_tower"] = json!("0");
    });
    let catalog = catalog();
    // The selection's palette before the edit, as the web sends it with every slice and save.
    let overrides = ConfigOverrides::from_json(
        br##"{"filament_colour":["#CF3020","#307CC0"],
              "filament_multi_colour":["#CF3020","#307CC0"],
              "filament_colour_type":["1","1"]}"##,
    )
    .unwrap();
    let request = ProfileSliceRequest {
        filename: "two-slots.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = ares_core::import_three_mf(
        project,
        ares_core::LoadStrategy::LOAD_MODEL
            | ares_core::LoadStrategy::LOAD_CONFIG
            | ares_core::LoadStrategy::LOAD_AUXILIARY,
        request,
    )
    .await
    .unwrap();
    let mut session =
        PlaterSession::from_import_with_presets(imported, "two-slots.3mf", &catalog, &[]).unwrap();
    session
        .edit_filament_slots(colour(2, &["#00C1AE", "#0055FF"], true))
        .unwrap();
    let gcode = sliced(&mut session, request).await;
    assert_eq!(
        gcode_value(&gcode, "filament_colour").as_deref(),
        Some("#CF3020;#00C1AE")
    );
    // escape_strings_cstyle (Config.cpp:113-121) quotes a value holding a space.
    assert_eq!(
        gcode_value(&gcode, "filament_multi_colour").as_deref(),
        Some(r##"#CF3020;"#00C1AE #0055FF""##)
    );
    assert_eq!(
        gcode_value(&gcode, "extruder_colour").as_deref(),
        Some("#CF3020;#00C1AE")
    );
    assert_eq!(gcode_value(&gcode, "filament_colour_type"), None);
    // The recolour recomputed the slot's transitions (205/229 before the edit). The G-code writes
    // the matrix times flush_multiplier, 0.3 in this project (GCode.cpp:8275-8293).
    let session_matrix = matrix(&session);
    assert_ne!([session_matrix[1], session_matrix[2]], [205.0, 229.0]);
    let scaled: Vec<f64> = session_matrix
        .iter()
        .map(|value| (value * 0.3).round())
        .collect();
    assert_eq!(flush(&gcode), scaled);

    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    let settings = saved_settings(saved);
    assert_eq!(settings["filament_colour"], json!(["#CF3020", "#00C1AE"]));
    assert_eq!(
        settings["filament_multi_colour"],
        json!(["#CF3020", "#00C1AE #0055FF"])
    );
    assert_eq!(settings["filament_colour_type"], json!(["1", "0"]));
    let saved_matrix: Vec<f64> =
        serde_json::from_value::<Vec<String>>(settings["flush_volumes_matrix"].clone())
            .unwrap()
            .iter()
            .map(|value| value.parse().unwrap())
            .collect();
    assert_eq!(saved_matrix, session_matrix);
}
