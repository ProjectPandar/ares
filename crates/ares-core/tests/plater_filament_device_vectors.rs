use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MACHINE: &str = "Bambu Lab X1 Carbon 0.4 nozzle";
const PROCESS: &str = "0.20mm Standard @BBL X1C";
const DEVICE_KEY: &str = "filament_dev_ams_drying_temperature";

fn project() -> Vec<u8> {
    let source = include_bytes!("../../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["filament_settings_id"] = json!(["First PLA", "Second PLA"]);
        config["inherits_group"] = json!(["", "", "", ""]);
        config["enable_prime_tower"] = json!("0");
        output
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&config).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn filament(name: &str, dev: &[(&str, Value)]) -> Value {
    let mut config =
        json!({"type": "filament", "name": name, "from": "system", "instantiation": "true"});
    for (key, values) in dev {
        config[format!("filament_dev_{key}")] = values.clone();
    }
    config
}

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "first.json"}, {"sub_path": "second.json"}]
        },
        "files": {
            "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": MACHINE, "from": "system", "instantiation": "true",
                "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4",
                "single_extruder_multi_material": "1", "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {
                "type": "process", "name": PROCESS, "from": "system", "instantiation": "true",
                "enable_prime_tower": "0"
            },
            "first.json": filament("First PLA", &[("ams_drying_ams_limitations", json!(["1"])), ("ams_drying_heat_distortion_temperature", json!([35])), ("ams_drying_temperature", json!([35, 37])), ("ams_drying_time", json!([1, 2])), ("chamber_drying_bed_temperature", json!([70])), ("chamber_drying_time", json!([12])), ("drying_cooling_temperature", json!([45])), ("drying_softening_temperature", json!([50]))]),
            "second.json": filament("Second PLA", &[("ams_drying_ams_limitations", json!(["0", "1"])), ("ams_drying_heat_distortion_temperature", json!([45, 50])), ("ams_drying_temperature", json!([41, 43, 47])), ("ams_drying_time", json!([3, 4, 5])), ("chamber_drying_bed_temperature", json!([70, 80])), ("chamber_drying_time", json!([12, 13])), ("drying_cooling_temperature", json!([45, 46])), ("drying_softening_temperature", json!([50, 51]))]),
        }
    }], "imports": []})
    .to_string()
}

async fn emitted_temperatures(
    session: &mut PlaterSession,
    request: ProfileSliceRequest<'_>,
) -> String {
    let output = slice_plater_with_profiles(
        session,
        request,
        false,
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let marker = format!("; {DEVICE_KEY} = ");
    std::str::from_utf8(&output.gcode)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(&marker))
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn editing_physical_slots_keeps_whole_device_vectors_with_their_presets() {
    let catalog = catalog();
    let request = ProfileSliceRequest {
        filename: "two-materials.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &ConfigOverrides::default(),
        placement: Placement::None,
    };
    let mut session = PlaterSession::load_with_profiles(project(), request)
        .await
        .unwrap();
    assert_eq!(
        emitted_temperatures(&mut session, request).await,
        "35,37,41,43,47"
    );
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    assert_eq!(
        emitted_temperatures(&mut session, request).await,
        "35,37,41,43,47,41,43,47"
    );
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 1 })
        .unwrap();
    assert_eq!(
        emitted_temperatures(&mut session, request).await,
        "41,43,47,41,43,47"
    );
}

#[tokio::test]
async fn reopening_a_project_saved_with_its_presets_keeps_only_surviving_filaments() {
    let catalog = catalog();
    let request = ProfileSliceRequest {
        filename: "two-materials.3mf",
        catalog_json: &catalog,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides: &ConfigOverrides::default(),
        placement: Placement::None,
    };
    let mut session = PlaterSession::load_with_profiles(project(), GuiProfileSliceRequest(request))
        .await
        .unwrap();
    let before = session.filament_slots();
    assert_eq!(before.slots.len(), 2);
    assert_eq!(before.slots[0].preset, "First PLA");
    assert_eq!(before.slots[1].preset, "Second PLA");
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 1 })
        .unwrap();

    let bytes = session
        .save_project_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    let reopened = PlaterSession::load(bytes).unwrap();
    assert_eq!(reopened.filament_slots().slots, &before.slots[1..]);
}

fn window_catalog() -> String {
    json!({"vendors": [{
        "id": "BBL",
        "index": {
            "name": "BBL",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "basic.json"}, {"sub_path": "four.json"}, {"sub_path": "p2.json"}]
        },
        "files": {
            "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
            "printer.json": {"type": "machine", "name": MACHINE, "from": "system", "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
            "process.json": {"type": "process", "name": PROCESS, "from": "system", "instantiation": "true", "layer_height": "0.2"},
            "p2.json": {"type": "filament", "name": "P2 PLA", "from": "system", "instantiation": "true", "inherits": "Bambu PLA Basic @BBL X1C", "compatible_printers": [MACHINE]},
            "basic.json": {"type": "filament", "name": "Bambu PLA Basic @BBL X1C", "from": "system", "instantiation": "true", "filament_type": ["PLA"], "compatible_printers": [MACHINE]},
            "four.json": {"type": "filament", "name": "Four", "from": "system", "instantiation": "true", "filament_type": ["PLA"], "compatible_printers": [MACHINE], "filament_dev_ams_drying_temperature": ["45", "50", "55", "60"]}
        }
    }], "imports": []}).to_string()
}

fn saved_raw(bytes: &[u8], name: &str) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entry = archive.by_name(name).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

async fn window_saved(filaments: &[&str]) -> Value {
    let catalog = window_catalog();
    let overrides = ConfigOverrides::default();
    let selection =
        json!({"machine": MACHINE, "process": PROCESS, "filaments": filaments}).to_string();
    let request = || ProfileSliceRequest {
        filename: "p2-list.3mf",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let session = PlaterSession::load_with_profiles(
        include_bytes!("../../../tests/parity/opened-preset-selection/p2-list.3mf").to_vec(),
        GuiProfileSliceRequest(request()),
    )
    .await
    .unwrap();
    let saved = session
        .save_project_with_profiles(GuiProfileSliceRequest(request()))
        .unwrap();
    saved_raw(&saved, "Metadata/project_settings.config")
}

#[tokio::test]
async fn window_save_writes_device_counts_for_its_slot_count() {
    let three = window_saved(&[
        "P2 PLA",
        "Bambu PLA Basic @BBL X1C",
        "Bambu PLA Basic @BBL X1C",
    ])
    .await;
    let counts = three["filament_dev_value_count"].as_array().unwrap();
    assert_eq!(counts.len(), 8);
    for entry in counts {
        let numbers = entry.as_str().unwrap().split(':').nth(1).unwrap();
        assert_eq!(numbers.split(',').count(), 3);
    }

    let two = window_saved(&["Bambu PLA Basic @BBL X1C", "Four"]).await;
    let counts = two["filament_dev_value_count"].as_array().unwrap();
    assert_eq!(counts.len(), 8);
    for entry in counts {
        let numbers = entry.as_str().unwrap().split(':').nth(1).unwrap();
        assert_eq!(numbers.split(',').count(), 2);
    }
    assert!(
        counts
            .iter()
            .any(|entry| entry == "filament_dev_ams_drying_temperature:1,4")
    );
    assert_eq!(two[DEVICE_KEY], json!(["0", "45", "50", "55", "60"]));

    let one = window_saved(&["P2 PLA"]).await;
    assert!(
        !one.as_object()
            .unwrap()
            .contains_key("filament_dev_value_count")
    );
    assert_eq!(one[DEVICE_KEY].as_array().unwrap().len(), 1);
}

const DEV_KEYS: [&str; 8] = [
    "filament_dev_ams_drying_ams_limitations",
    "filament_dev_ams_drying_heat_distortion_temperature",
    "filament_dev_ams_drying_temperature",
    "filament_dev_ams_drying_time",
    "filament_dev_chamber_drying_bed_temperature",
    "filament_dev_chamber_drying_time",
    "filament_dev_drying_cooling_temperature",
    "filament_dev_drying_softening_temperature",
];

fn saved_config(session: &PlaterSession, catalog: &str, filaments: &[&str]) -> Value {
    let selection =
        json!({"machine": MACHINE, "process": PROCESS, "filaments": filaments}).to_string();
    let count = filaments.len();
    let matrix: Vec<String> = (0..count * count)
        .map(|index| {
            if index / count == index % count {
                "0"
            } else {
                "205"
            }
            .to_owned()
        })
        .collect();
    let overrides = ConfigOverrides::from_json(
        &serde_json::to_vec(&json!({
            "filament_colour": vec!["#112233"; count],
            "filament_multi_colour": vec!["#112233"; count],
            "filament_colour_type": vec!["1"; count],
            "flush_volumes_matrix": matrix,
            "flush_volumes_vector": vec!["140"; 2 * count],
            "flush_multiplier": ["0.3"],
        }))
        .unwrap(),
    )
    .unwrap();
    let request = ProfileSliceRequest {
        filename: "two-materials.3mf",
        catalog_json: catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let bytes = session
        .save_project_with_profiles(GuiProfileSliceRequest(request))
        .unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut config = Vec::new();
    member.read_to_end(&mut config).unwrap();
    serde_json::from_slice(&config).unwrap()
}

fn assert_dev_vectors(config: &Value, catalog_json: &str, order: &[&str], label: &str) {
    let catalog: Value = serde_json::from_str(catalog_json).unwrap();
    for key in DEV_KEYS {
        let expected: Vec<Value> = order
            .iter()
            .flat_map(|file| {
                catalog["vendors"][0]["files"][*file][key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|value| Value::String(value.to_string().trim_matches('"').to_owned()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let actual = config[key]
            .as_array()
            .unwrap_or_else(|| panic!("{label}: missing {key}"));
        let actual: Vec<Value> = actual
            .iter()
            .map(|value| Value::String(value.to_string().trim_matches('"').to_owned()))
            .collect();
        assert_eq!(
            actual, expected,
            "{label}: {key} ids={} count={:?}",
            config["filament_settings_id"], config["filament_dev_value_count"]
        );
    }
}

#[test]
fn explicit_selection_slot_edits_rebuild_every_device_vector() {
    let catalog = catalog();
    let mut session = PlaterSession::load(project()).unwrap();
    session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
    let config = saved_config(&session, &catalog, &["First PLA", "Second PLA"]);
    assert_dev_vectors(
        &config,
        &catalog,
        &["first.json", "second.json", "second.json"],
        "add",
    );

    let mut session = PlaterSession::load(project()).unwrap();
    session
        .edit_filament_slots(FilamentSlotEdit::Delete { slot: 1 })
        .unwrap();
    let config = saved_config(
        &session,
        &catalog,
        &["First PLA", "Second PLA", "First PLA"],
    );
    assert_dev_vectors(
        &config,
        &catalog,
        &["second.json", "first.json"],
        "delete first",
    );

    let session = PlaterSession::load(project()).unwrap();
    let config = saved_config(&session, &catalog, &["First PLA", "First PLA"]);
    assert_dev_vectors(
        &config,
        &catalog,
        &["first.json", "first.json"],
        "change one",
    );
}
