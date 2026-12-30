//! Shared fixtures for S3 overlay parity tests.

use ares_core::{
    ConfigOverrides, PresetSelection, PublishedConfig, PublishedOverlayInput,
    apply_published_overlay, parse_published_metadata_pairs,
};
use serde_json::{Map, Value, json};

pub(super) fn overrides(value: &Value) -> ConfigOverrides {
    serde_json::from_value(value.clone()).unwrap()
}

pub(super) fn changed(before: &Value, after: &Value) -> Value {
    let mut result = Map::new();
    for (key, value) in after.as_object().unwrap() {
        if before.get(key) != Some(value) {
            result.insert(key.clone(), value.clone());
        }
    }
    Value::Object(result)
}

pub(super) fn record(name: &str, filament_id: &str, visible: bool, config: Value) -> Value {
    json!({
        "name": name,
        "version": "0.0.0.0",
        "default": false,
        "system": false,
        "external": false,
        "project_local": false,
        "visible": visible,
        "dirty": false,
        "filament_id": filament_id,
        "config": config
    })
}

fn selection(records: &[Value]) -> PresetSelection {
    let default = |kind: &str| {
        json!({
            "name": format!("Default {kind}"),
            "version": "0.0.0.0",
            "default": true,
            "system": false,
            "external": false,
            "project_local": false,
            "visible": false,
            "dirty": false,
            "filament_id": "",
            "config": {}
        })
    };
    let state = |selected: Value, edited: Value, records: Vec<Value>| {
        json!({
            "outcome": "existing_clean",
            "selected": selected,
            "edited": edited,
            "dirty": false,
            "modified": false,
            "dirty_options": [],
            "records": records
        })
    };
    let default_process = default("Process");
    let default_printer = default("Printer");
    let default_filament = default("Filament");
    let mut filament_records = vec![default_filament.clone()];
    filament_records.extend_from_slice(records);
    let value = json!({
        "process": state(default_process.clone(), default_process, vec![default("Process")]),
        "printer": state(default_printer.clone(), default_printer, vec![default("Printer")]),
        "filament": state(default_filament.clone(), default_filament, filament_records)
    });
    serde_json::from_value(value).unwrap()
}

pub(super) fn metadata(
    keys: Value,
    materials: Value,
    payload: &str,
    layout: Option<Value>,
) -> Value {
    let payload = if payload.contains("filament_colour") {
        payload.to_owned()
    } else {
        format!("filament_colour = #FF0000\n{payload}")
    };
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

pub(super) fn overlay_case(receiver: Value, meta: Value) {
    let Some(expected) = super::published_load::probe(&json!({
        "mode": "overlay",
        "receiver": receiver,
        "metadata": meta
    })) else {
        return;
    };
    let process = receiver["process_config"].clone();
    let printer = receiver["printer_config"].clone();
    let project = receiver["project"].clone();
    let slots: Vec<String> = serde_json::from_value(receiver["slots"].clone()).unwrap();
    let records: Vec<Value> = receiver["filament_records"].as_array().unwrap().clone();
    let filaments = slots
        .iter()
        .map(|name| {
            records
                .iter()
                .find(|record| record["name"].as_str() == Some(name.as_str()))
                .map(|record| overrides(&record["config"]))
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    let entries: Vec<(String, String)> = meta
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned()))
        .collect();
    let published =
        parse_published_metadata_pairs(&entries).unwrap_or_else(PublishedConfig::default);
    let selection = selection(&records);
    let output = apply_published_overlay(&PublishedOverlayInput {
        catalog: &ares_core::PresetCatalogHandle::new(),
        selection: &selection,
        process: &overrides(&process),
        printer: &overrides(&printer),
        filaments: &filaments,
        project: &overrides(&project),
        published: &published,
    })
    .unwrap();

    assert_eq!(
        changed(&process, &output.process.to_settings_json()),
        expected["process"],
        "process"
    );
    assert_eq!(
        changed(&printer, &output.printer.to_settings_json()),
        expected["printer"],
        "printer"
    );
    let mut actual_project = changed(&project, &output.project.to_settings_json());
    let mut expected_project = expected["project"].clone();
    for side_effect in [
        "flush_volumes_matrix",
        "flush_volumes_vector",
        "flush_multiplier",
        "wipe_tower_rotation_angle",
    ] {
        actual_project.as_object_mut().unwrap().remove(side_effect);
        expected_project
            .as_object_mut()
            .unwrap()
            .remove(side_effect);
    }
    assert_eq!(actual_project, expected_project, "project");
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
    for (index, filament) in output.filaments.iter().enumerate() {
        let after = filament.to_settings_json();
        let output_name = &output.slots[index];
        let replacement = records
            .iter()
            .find(|record| record["name"].as_str() == Some(output_name.as_str()))
            .map(|record| record["config"].clone());
        let before = replacement.unwrap_or_else(|| {
            filaments
                .get(index)
                .map(|value| value.to_settings_json())
                .unwrap_or(Value::Object(Map::new()))
        });
        let actual_diff = changed(&before, &after);
        let probe_diff = &expected_filaments[index];
        let known = records
            .iter()
            .any(|record| record["name"].as_str() == Some(output_name.as_str()))
            || output_name == &slots[index];
        if known {
            assert_eq!(actual_diff, *probe_diff, "filament slot {index}");
        } else {
            for (key, value) in actual_diff.as_object().unwrap() {
                assert_eq!(
                    probe_diff.get(key),
                    Some(value),
                    "detached filament slot {index} key {key}"
                );
            }
        }
    }
}

pub(super) fn base_project(slots: &[&str]) -> Value {
    let mut colours = vec!["#FF0000".to_owned(); slots.len()];
    let mut types = vec!["PLA".to_owned(); slots.len()];
    let mut vendors = vec!["Generic".to_owned(); slots.len()];
    let mut ids = vec!["GFL99".to_owned(); slots.len()];
    let mut diameters = vec!["1.75".to_owned(); slots.len()];
    let mut self_index = (1..=slots.len())
        .map(|index| index.to_string())
        .collect::<Vec<_>>();
    let variants = vec!["Direct Drive Standard".to_owned(); slots.len()];
    let maps = vec!["1".to_owned(); slots.len()];
    let volumes = vec!["0".to_owned(); slots.len()];
    let mixed = vec!["0".to_owned(); slots.len()];
    let empty = vec![String::new(); slots.len()];
    json!({
        "filament_settings_id": slots,
        "filament_colour": std::mem::take(&mut colours),
        "filament_multi_colour": vec!["x"; slots.len()],
        "filament_nozzle_map": vec!["1"; slots.len()],
        "filament_colour_type": vec!["1"; slots.len()],
        "filament_type": std::mem::take(&mut types),
        "filament_vendor": std::mem::take(&mut vendors),
        "filament_ids": std::mem::take(&mut ids),
        "filament_diameter": std::mem::take(&mut diameters),
        "filament_self_index": std::mem::take(&mut self_index),
        "filament_extruder_variant": variants,
        "filament_map": maps,
        "filament_volume_map": volumes,
        "filament_is_mixed": mixed,
        "filament_mixed_components": vec!["x"; slots.len()],
        "filament_mixed_sublayer_ratios": vec!["x"; slots.len()],
        "filament_mixed_gradient": vec!["0"; slots.len()],
        "filament_mixed_gradient_range": vec!["x"; slots.len()],
        "filament_mixed_gradient_curve": vec!["x"; slots.len()],
        "filament_mixed_gradient_per_part": vec!["0"; slots.len()],
        "nozzle_volume_type": vec!["Standard"; slots.len()]
    })
}

pub(super) fn receiver(
    process: Value,
    printer: Value,
    records: Vec<Value>,
    slots: &[&str],
    project: Value,
) -> Value {
    json!({
        "process_config": process,
        "printer_config": printer,
        "filament_records": records,
        "slots": slots,
        "project": project
    })
}

pub(super) fn single_receiver(process: Value, printer: Value) -> Value {
    receiver(
        process,
        printer,
        vec![record(
            "My PLA",
            "GFL99",
            true,
            json!({"filament_type": ["PLA"], "filament_vendor": ["Generic"], "filament_colour": ["#FF0000"], "filament_retraction_length": ["0.5"]}),
        )],
        &["My PLA"],
        base_project(&["My PLA"]),
    )
}
