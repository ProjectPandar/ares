//! Published overlay comparison helpers and assertions.

use ares_core::{
    ConfigOverrides, PresetSelection, ProfileKind, PublishedOverlayInput, apply_published_overlay,
    parse_published_metadata_pairs,
};
use serde_json::{Map, Value, json};

use super::published_load::probe;
pub(super) use super::published_overlay_fixture::{A1, CREALITY, Fixture, H2D, fixture};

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

pub(super) fn overlay_case(
    fixture: &Fixture,
    process_config: Value,
    printer_config: Value,
    metadata: Value,
) {
    overlay_case_with_project(
        fixture,
        process_config,
        printer_config,
        metadata,
        fixture.project.clone(),
    );
}

pub(super) fn overlay_case_with_project(
    fixture: &Fixture,
    process_config: Value,
    printer_config: Value,
    metadata: Value,
    project_value: Value,
) {
    let request = json!({
        "mode": "overlay",
        "real": true,
        "data_dir": fixture.data_dir,
        "printer_preset": fixture.printer,
        "process_preset": fixture.process,
        "extra_filaments": fixture.extra_filaments,
        "receiver": {
            "slots": fixture.slots,
            "project": project_value,
            "process_config": process_config,
            "printer_config": printer_config
        },
        "metadata": metadata
    });
    let Some(expected) = probe(&request) else {
        return;
    };
    let entries: Vec<(String, String)> = metadata
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned()))
        .collect();
    let published = parse_published_metadata_pairs(&entries).unwrap_or_default();
    let selection: PresetSelection = serde_json::from_value(fixture.selection.clone()).unwrap();
    let process_overrides: ConfigOverrides =
        serde_json::from_value(process_config.clone()).unwrap();
    let printer_overrides: ConfigOverrides =
        serde_json::from_value(printer_config.clone()).unwrap();
    let process = fixture
        .process_config
        .with_overrides(&process_overrides)
        .unwrap();
    let printer = fixture
        .printer_config
        .with_overrides(&printer_overrides)
        .unwrap();
    let project: ConfigOverrides = serde_json::from_value(project_value).unwrap();
    let filaments = fixture
        .handle
        .preset_config_overrides(ProfileKind::Filament, &fixture.slots)
        .unwrap();
    let output = apply_published_overlay(&PublishedOverlayInput {
        catalog: &fixture.handle,
        selection: &selection,
        process: &process,
        printer: &printer,
        filaments: &filaments,
        project: &project,
        published: &published,
    })
    .unwrap();
    assert_eq!(
        changed(
            &process.to_settings_json(),
            &output.process.to_settings_json()
        ),
        expected["process"],
        "process"
    );
    assert_eq!(
        changed(
            &printer.to_settings_json(),
            &output.printer.to_settings_json()
        ),
        expected["printer"],
        "printer"
    );
    assert_eq!(
        changed(
            &project.to_settings_json(),
            &output.project.to_settings_json()
        ),
        expected["project"],
        "project"
    );
    assert_eq!(json!(output.slots), expected["slots"], "slots");
    assert_eq!(
        json!(output.skipped_keys),
        expected["skipped_keys"],
        "skipped"
    );
    assert_eq!(
        json!(output.material_replacements),
        expected["material_replacements"],
        "replacements"
    );
    assert_eq!(
        json!(output.mixed_slot_relocations),
        expected["mixed_slot_relocations"],
        "relocations"
    );
    let expected_filaments = expected["filaments"].as_array().unwrap();
    assert_eq!(
        output.filaments.len(),
        expected_filaments.len(),
        "filament count"
    );
    for (index, filament) in output.filaments.iter().enumerate() {
        assert_eq!(
            filament.to_settings_json(),
            expected_filaments[index],
            "filament slot {index}"
        );
    }
}
