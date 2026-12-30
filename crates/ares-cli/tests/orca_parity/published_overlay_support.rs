//! Published overlay comparison helpers: the receiver session is opened with
//! explicit printer/process/filament selection, the published file through the
//! S4a session path, and both session states are compared with the source probe.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest, import_three_mf,
};
use serde_json::{Map, Value, json};

use super::published_load::probe;
pub(super) use super::published_overlay_fixture::{A1, CREALITY, Fixture, H2D, fixture};
const METADATA_KEYS: &[&str] = &["type", "from", "instantiation"];

pub(super) fn metadata(
    keys: Value,
    materials: Value,
    payload: &str,
    layout: Option<Value>,
) -> Value {
    let mut payload = if payload.contains("wipe_tower_x") {
        payload.to_owned()
    } else {
        format!("wipe_tower_x = 15\nwipe_tower_y = 220\nwipe_tower_rotation_angle = 0\n{payload}")
    };
    if !payload.contains("filament_colour") {
        payload = format!(
            "filament_colour = #FF0000\nfilament_type = PLA\nfilament_vendor = Generic\nfilament_ids = GFL99\nfilament_diameter = 1.75\nfilament_self_index = 1\nfilament_extruder_variant = Direct Drive Standard\n{payload}"
        );
    }
    let mut map = Map::new();
    map.insert("orca_published".into(), json!("1"));
    map.insert("orca_published_keys".into(), json!(keys.to_string()));
    map.insert(
        "orca_published_material_keys".into(),
        json!(materials.to_string()),
    );
    map.insert("orca_published_config".into(), json!(payload));
    if let Some(layout) = layout {
        map.insert(
            "orca_published_extruder_layout".into(),
            json!(layout.to_string()),
        );
    }
    Value::Object(map)
}

macro_rules! material_entry {
    (
        $slot:expr,
        $filament_type:expr,
        $preset_name:expr,
        $setting_id:expr,
        $filament_id:expr,
        $keys:expr,
        $full:expr,
        $full_keys:expr,
        $publish_type:expr,
        $publish_type_value:expr,
        $publish_color:expr,
        $color:expr $(,)?
    ) => {
        json!({
            "material": {
                "filament_type": $filament_type,
                "filament_vendor": "Generic",
                "filament_id": $filament_id,
                "setting_id": $setting_id,
                "name": $preset_name
            },
            "slot": $slot,
            "keys": $keys,
            "full": $full,
            "full_keys": $full_keys,
            "publish_type": $publish_type,
            "type": $publish_type_value,
            "publish_color": $publish_color,
            "color": $color
        })
    };
}
pub(super) use material_entry;

pub(super) fn changed(before: &Value, after: &Value) -> Value {
    let mut result = Map::new();
    for (key, value) in after.as_object().unwrap() {
        if before.get(key) != Some(value) {
            result.insert(key.clone(), value.clone());
        }
    }
    Value::Object(result)
}

fn repo_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn published_archive(metadata: &Value) -> Vec<u8> {
    let base = fs::read(repo_path("tests/parity/published-load/published-cube.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            let open_end = text.find('>').unwrap() + 1;
            let resources = text.find("<resources").unwrap();
            let mut model = text[..open_end].to_owned();
            for (key, value) in metadata.as_object().unwrap() {
                let value = quick_xml::escape::escape(value.as_str().unwrap());
                model.push_str(&format!("<metadata name=\"{key}\">{value}</metadata>"));
            }
            model.push_str(&text[resources..]);
            bytes = model.into_bytes();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn project_settings(bytes: &[u8]) -> Value {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}

const PROJECT_KEYS: &[&str] = &[
    "filament_settings_id",
    "filament_colour",
    "filament_multi_colour",
    "filament_colour_type",
    "filament_type",
    "filament_vendor",
    "filament_ids",
    "filament_diameter",
    "filament_self_index",
    "filament_extruder_variant",
    "filament_map",
    "filament_nozzle_map",
    "filament_volume_map",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
    "filament_mixed_gradient",
    "filament_mixed_gradient_range",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
    "nozzle_volume_type",
    "flush_multiplier",
    "flush_volumes_vector",
    "flush_volumes_matrix",
    "wipe_tower_x",
    "wipe_tower_y",
    "wipe_tower_rotation_angle",
];

fn probe_project(settings: &Value) -> Value {
    let mut result = Map::new();
    if let Some(object) = settings.as_object() {
        for key in PROJECT_KEYS {
            if let Some(value) = object.get(*key) {
                result.insert((*key).to_owned(), value.clone());
            }
        }
    }
    Value::Object(result)
}

fn strip_metadata(mut profile: Value) -> Value {
    if let Some(object) = profile.as_object_mut() {
        for key in METADATA_KEYS {
            object.remove(*key);
        }
        object.remove("name");
    }
    profile
}

fn profiles(session: &PlaterSession) -> Vec<Value> {
    let selection = session
        .project()
        .preset_selection()
        .expect("explicit selection keeps its preset state");
    let mut result = vec![
        serde_json::to_value(&selection.printer.edited.config).unwrap(),
        serde_json::to_value(&selection.process.edited.config).unwrap(),
    ];
    result.extend(
        selection
            .filaments
            .iter()
            .map(|state| serde_json::to_value(&state.edited.config).unwrap()),
    );
    result
}

fn override_map(
    process_config: &Value,
    printer_config: &Value,
    project_value: &Value,
) -> ConfigOverrides {
    let mut merged = Map::new();
    for source in [project_value, printer_config, process_config] {
        if let Some(object) = source.as_object() {
            for (key, value) in object {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    ConfigOverrides::from_json(&serde_json::to_vec(&Value::Object(merged)).unwrap()).unwrap()
}

struct Runtime;
impl Runtime {
    fn new() -> Self {
        Self
    }
    fn block<F: std::future::Future>(self, future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }
}

pub(super) fn neutral_metadata() -> Value {
    json!({
        "orca_published": "1",
        "orca_published_keys": "[]",
        "orca_published_material_keys": "[]",
        "orca_published_config": "layer_height = 0.2\n"
    })
}

fn receiver_session(fixture: &Fixture, overrides: &ConfigOverrides) -> PlaterSession {
    published_session(fixture, overrides, &neutral_metadata())
}

pub(super) fn try_published_session(
    fixture: &Fixture,
    overrides: &ConfigOverrides,
    metadata: &Value,
) -> Result<PlaterSession, ares_core::SliceError> {
    let bytes = published_archive(metadata);
    let request = ProfileSliceRequest {
        filename: "published.3mf",
        catalog_json: &fixture.catalog_json,
        selection_json: &fixture.selection_json,
        plate: None,
        overrides,
        placement: Placement::None,
    };
    let imported = Runtime::new().block(import_three_mf(
        &bytes,
        LoadStrategy::CHECK_VERSION
            | LoadStrategy::LOAD_MODEL
            | LoadStrategy::LOAD_CONFIG
            | LoadStrategy::LOAD_AUXILIARY,
        request,
    ))?;
    PlaterSession::from_import_with_presets(
        imported,
        "published.3mf",
        &fixture.catalog_json,
        &fixture.installed,
    )
}

fn published_session(
    fixture: &Fixture,
    overrides: &ConfigOverrides,
    metadata: &Value,
) -> PlaterSession {
    try_published_session(fixture, overrides, metadata).unwrap()
}

pub(super) fn overlay_case(
    fixture: &Fixture,
    process_config: Value,
    printer_config: Value,
    metadata: Value,
) {
    overlay_case_with_project(fixture, process_config, printer_config, metadata, json!({}));
}

pub(super) fn overlay_case_with_project(
    fixture: &Fixture,
    process_config: Value,
    printer_config: Value,
    metadata: Value,
    project_value: Value,
) {
    let overrides = override_map(&process_config, &printer_config, &project_value);
    let receiver = receiver_session(fixture, &overrides);
    let receiver_profiles = profiles(&receiver);
    let receiver_machine = receiver_profiles[0].clone();
    let receiver_process = receiver_profiles[1].clone();
    let receiver_settings =
        project_settings(&receiver.save_project(&ConfigOverrides::default()).unwrap());

    let request = json!({
        "mode": "overlay",
        "real": true,
        "data_dir": fixture.data_dir,
        "printer_preset": fixture.printer,
        "process_preset": fixture.process,
        "printer_variant": fixture.printer_variant,
        "installed_filaments": fixture.installed,
        "extra_filaments": fixture.extra_filaments,
        "receiver": {
            "slots": fixture.slots,
            "project": probe_project(&receiver_settings),
            "process_config": strip_metadata(receiver_process.clone()),
            "printer_config": strip_metadata(receiver_machine.clone())
        },
        "metadata": metadata.clone()
    });
    let Some(expected) = probe(&request) else {
        return;
    };

    let published = published_session(fixture, &overrides, &metadata);
    let after_profiles = profiles(&published);
    let after_settings =
        project_settings(&published.save_project(&ConfigOverrides::default()).unwrap());
    let report = published.published_open().expect("published open report");

    assert_eq!(
        changed(&receiver_process, &after_profiles[1]),
        expected["process"],
        "process"
    );
    assert_eq!(
        changed(&receiver_machine, &after_profiles[0]),
        expected["printer"],
        "printer"
    );
    let after_project = probe_project(&after_settings);
    for (key, value) in expected["project"].as_object().unwrap() {
        assert_eq!(after_project.get(key), Some(value), "project key {key}");
    }
    let slots = published
        .project()
        .settings()
        .project
        .preset
        .filament_settings_id
        .0
        .clone();
    let expected_slots = expected["slots"].as_array().unwrap();
    let expected_slot_names = expected_slots
        .iter()
        .map(|slot| slot.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(slots, expected_slot_names, "slots");
    assert_eq!(
        json!(report.skipped_keys),
        expected["skipped_keys"],
        "skipped"
    );
    assert_eq!(
        json!(report.material_replacements),
        expected["material_replacements"],
        "replacements"
    );
    let relocations: BTreeMap<String, usize> = report
        .mixed_slot_relocations
        .iter()
        .map(|(from, to)| (from.to_string(), *to))
        .collect();
    assert_eq!(
        serde_json::to_value(relocations).unwrap(),
        expected["mixed_slot_relocations"],
        "relocations"
    );
    let expected_filaments = expected["filaments"].as_array().unwrap();
    assert_eq!(
        after_profiles.len() - 2,
        expected_filaments.len(),
        "filament count"
    );
    for (index, expected_filament) in expected_filaments.iter().enumerate() {
        let actual = &after_profiles[index + 2];
        for (key, value) in expected_filament.as_object().unwrap() {
            assert_eq!(
                actual.get(key),
                Some(value),
                "filament slot {index} key {key}"
            );
        }
    }
}
