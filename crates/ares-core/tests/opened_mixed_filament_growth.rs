use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, LoadStrategy, Placement,
    PlaterSession, PresetEdit, ProfileKind, ProfileSliceRequest, SlicerContext,
    slice_plater_with_profiles,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const SOURCE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const EXPECTED: [&str; 5] = ["Acme PETG", "Acme PLA", "Acme PETG", "Acme PLA", "Acme PLA"];
const PROJECT_PRESET_EXPECTED: [&str; 5] = [
    "Acme PETG",
    "Acme PLA(mixed.3mf)",
    "Acme PETG",
    "Acme PLA(mixed.3mf)",
    "Acme PLA(mixed.3mf)",
];

fn catalog() -> String {
    let printer = json!({
        "type": "machine", "name": "Acme U1", "from": "system", "instantiation": "true",
        "printer_model": "Acme U1", "printer_variant": "0.4",
        "single_extruder_multi_material": "0", "printer_technology": "FFF",
        "nozzle_diameter": [0.4, 0.4, 0.4, 0.4],
        "printer_extruder_id": ["1", "2", "3", "4"],
        "printer_extruder_variant": vec!["Direct Drive Standard"; 4],
        "printable_area": ["0x0", "256x0", "256x256", "0x256"], "printable_height": "250"
    });
    let process = json!({
        "type": "process", "name": "Standard", "from": "system", "instantiation": "true",
        "enable_prime_tower": "0", "layer_height": "0.2"
    });
    let filament = |name: &str, kind: &str, density: &str| {
        json!({
            "type": "filament", "name": name, "from": "system", "instantiation": "true",
            "filament_type": kind, "filament_density": density,
            "filament_diameter": "1.75", "filament_vendor": "Acme"
        })
    };
    json!({
        "vendors": [{
            "id": "Acme",
            "index": {
                "name": "Acme",
                "machine_model_list": [{"name": "Acme U1", "sub_path": "model.json"}],
                "machine_list": [{"sub_path": "printer.json"}],
                "process_list": [{"sub_path": "process.json"}],
                "filament_list": [{"sub_path": "petg.json"}, {"sub_path": "pla.json"}]
            },
            "files": {
                "model.json": {"name": "Acme U1", "nozzle_diameter": "0.4"},
                "printer.json": printer,
                "process.json": process,
                "petg.json": filament("Acme PETG", "PETG", "1.25"),
                "pla.json": filament("Acme PLA", "PLA", "1.30")
            }
        }],
        "imports": []
    })
    .to_string()
}

fn project(pla_density: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        let map = config.as_object_mut().unwrap();
        for key in [
            "extruder_variant_list",
            "filament_self_index",
            "filament_extruder_variant",
        ] {
            map.remove(key);
        }
        for (key, value) in [
            ("printer_settings_id", json!("Acme U1")),
            ("printer_model", json!("Acme U1")),
            ("printer_variant", json!("0.4")),
            ("print_settings_id", json!("Standard")),
            ("nozzle_diameter", json!(["0.4", "0.4", "0.4", "0.4"])),
            ("single_extruder_multi_material", json!("0")),
            ("printer_technology", json!("FFF")),
            (
                "filament_settings_id",
                json!(["Acme PETG", "Acme PLA", "Acme PETG"]),
            ),
            ("filament_colour", json!(["#F2754E", "#00FF00", "#F2754E"])),
            (
                "filament_multi_colour",
                json!(["#F2754E", "#00FF00", "#F2754E"]),
            ),
            ("filament_colour_type", json!(["1", "1", "1"])),
            ("filament_is_mixed", json!(["0", "0", "1"])),
            ("filament_mixed_components", json!(["", "", "1,2"])),
            ("filament_mixed_sublayer_ratios", json!(["", "", "1,1"])),
            ("filament_map", json!(["1", "2", "1"])),
            ("filament_nozzle_map", json!(["0", "0", "0"])),
            ("filament_volume_map", json!(["0", "0", "0"])),
            ("filament_map_mode", json!("Manual")),
            ("filament_ids", json!(["", "", ""])),
            ("filament_type", json!(["PETG", "PLA", "PETG"])),
            ("filament_density", json!(["1.25", pla_density, "1.25"])),
            ("filament_diameter", json!(["1.75", "1.75", "1.75"])),
            ("filament_vendor", json!(["Acme", "Acme", "Acme"])),
            (
                "different_settings_to_system",
                json!(["", "", "filament_density", "", ""]),
            ),
            ("inherits_group", json!(["", "", "", "", ""])),
            (
                "compatible_machine_expression_group",
                json!(["", "", "", "", ""]),
            ),
            (
                "compatible_process_expression_group",
                json!(["", "", "", ""]),
            ),
            ("enable_prime_tower", json!("0")),
            ("extruder_ams_count", json!([])),
        ] {
            map.insert(key.to_owned(), value);
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&config).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn saved_settings(archive: Vec<u8>) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

async fn opened_mixed_names(pla_density: &str) -> (Vec<String>, Value, Value, String) {
    let catalog = catalog();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "mixed.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = ares_core::import_three_mf(
        project(pla_density),
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG,
        request,
    )
    .await
    .unwrap();
    let mut session =
        PlaterSession::from_import_with_presets(imported, "mixed.3mf", &catalog, &[]).unwrap();
    let selection = session
        .project()
        .preset_selection()
        .expect("opened selection");
    let names = selection
        .filaments
        .iter()
        .map(|state| state.selected.name.clone())
        .collect::<Vec<_>>();
    let saved = saved_settings(
        session
            .save_project_with_profiles(GuiProfileSliceRequest(request))
            .unwrap(),
    );
    let edit = ConfigOverrides::from_json(br#"{"layer_height":"0.12"}"#).unwrap();
    let edited = ConfigOverrides::default().with_preset_edits(vec![PresetEdit {
        kind: ProfileKind::Process,
        name: "Standard".to_owned(),
        overrides: edit,
    }]);
    let edited_request = ProfileSliceRequest {
        overrides: &edited,
        ..request
    };
    let output = slice_plater_with_profiles(
        &mut session,
        GuiProfileSliceRequest(edited_request),
        false,
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let gcode = String::from_utf8(output.gcode).unwrap();
    let line = gcode
        .lines()
        .find_map(|line| line.strip_prefix("; filament_settings_id = "))
        .expect("filament_settings_id header")
        .to_owned();
    assert!(gcode.contains("; layer_height = 0.12\n"));
    (
        names,
        saved["filament_settings_id"].clone(),
        saved["filament_is_mixed"].clone(),
        line,
    )
}

#[tokio::test]
async fn opened_mixed_project_grows_physical_slots_from_the_last_physical_preset() {
    let (names, saved, mixed, line) = opened_mixed_names("1.30").await;
    assert_eq!(names, EXPECTED);
    assert_eq!(saved, json!(EXPECTED));
    assert_eq!(mixed, json!(["0", "0", "1", "0", "0"]));
    assert_eq!(line, EXPECTED.map(|name| format!("\"{name}\"")).join(";"));
}

#[tokio::test]
async fn opened_mixed_project_keeps_a_project_local_last_physical_preset_name() {
    let (names, saved, mixed, line) = opened_mixed_names("1.33").await;
    assert_eq!(names, PROJECT_PRESET_EXPECTED);
    assert_eq!(saved, json!(PROJECT_PRESET_EXPECTED));
    assert_eq!(mixed, json!(["0", "0", "1", "0", "0"]));
    assert_eq!(
        line,
        PROJECT_PRESET_EXPECTED
            .map(|name| format!("\"{name}\""))
            .join(";")
    );
}
