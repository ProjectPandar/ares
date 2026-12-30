//! Real-preset row metadata and labels against the pinned SettingsIndex/UnsavedChangesDialog rules.
use std::io::Write;
use std::process::{Command, Stdio};

use ares_core::{
    ConfigOverrides, PresetCatalogHandle, PresetRef, preset_change_rows, preset_config,
};
use serde_json::{Value, json};

use super::support::{real_catalog, real_presets};

fn rows(catalog: &str, kind: &str, name: &str, edits: Value) -> Vec<Value> {
    let overrides = ConfigOverrides::from_json(edits.to_string().as_bytes()).unwrap();
    let rows = preset_change_rows(catalog, PresetRef { kind, name }, &overrides).unwrap();
    serde_json::to_value(rows)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn labels(bin: &std::path::Path, requests: &[Value]) -> Vec<Value> {
    let input: String = requests
        .iter()
        .map(|request| {
            let mut request = request.clone();
            request["mode"] = json!("label");
            format!("{}\n", request)
        })
        .collect();
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "value-text failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn label_request(
    kind: &str,
    key: &str,
    dirty: &[String],
    config: &Value,
    multiple: bool,
    bbl: bool,
    category: &str,
    group: &str,
    label: &str,
) -> Value {
    let mut request = json!({
        "type": kind, "key": key, "dirty_options": dirty, "multiple_extruders": multiple, "bbl": bbl,
        "option": {"category": category, "group": group, "label": label},
    });
    let (variant_key, id_key) = match kind {
        "process" => ("print_extruder_variant", "print_extruder_id"),
        "filament" => ("filament_extruder_variant", "filament_extruder_id"),
        _ => ("printer_extruder_variant", "printer_extruder_id"),
    };
    request["config"] = json!({
        variant_key: config.get(variant_key).cloned().unwrap_or(json!([])),
        id_key: config.get(id_key).cloned().unwrap_or(json!([])),
    });
    request
}

#[test]
fn row_labels_match_the_pinned_rule_on_real_presets() {
    let Some(bin) = crate::native_environment::binary("ARES_VALUE_TEXT_BIN") else {
        return;
    };
    let catalog = real_catalog();
    let handle = PresetCatalogHandle::from_json(&catalog).unwrap();
    let presets = real_presets(&handle, &catalog);
    let find = |kind: &str, name: &str| {
        presets
            .iter()
            .find(|(k, n)| k == kind && (n == name || n.contains(name)))
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| panic!("missing preset {kind} {name}"))
    };
    let h2d_process = find("process", "H2D");
    let h2d_machine = "Bambu Lab H2D 0.4 nozzle".to_owned();
    let h2d_filament = find("filament", "H2D");

    let process_config =
        serde_json::to_value(preset_config(&catalog, "process", &h2d_process).unwrap()).unwrap();
    let process_dirty = rows(
        &catalog,
        "process",
        &h2d_process,
        json!({"outer_wall_speed": ["11", "12", "13", "14"]}),
    );
    let keys: Vec<String> = process_dirty
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    assert!(keys.iter().any(|key| key == "outer_wall_speed#0"));
    assert!(keys.iter().any(|key| key == "outer_wall_speed#1"));
    let requests: Vec<Value> = process_dirty
        .iter()
        .map(|row| {
            label_request(
                "process",
                row["key"].as_str().unwrap(),
                &keys,
                &process_config,
                true,
                true,
                "Speed",
                "Speed",
                "Outer wall speed",
            )
        })
        .collect();
    let result = labels(&bin, &requests);
    for (row, out) in process_dirty.iter().zip(&result) {
        let variant = row["variant"].as_object().expect("variant metadata");
        assert!(
            variant["name"]
                .as_str()
                .unwrap()
                .starts_with("Direct Drive")
        );
        assert_eq!(
            out["category"].as_str().unwrap().contains("Extruder"),
            true,
            "{row} {out}"
        );
    }

    let machine_config =
        serde_json::to_value(preset_config(&catalog, "machine", &h2d_machine).unwrap()).unwrap();
    let machine_dirty = rows(
        &catalog,
        "machine",
        &h2d_machine,
        json!({"nozzle_diameter": ["0.5", "0.5"]}),
    );
    let keys: Vec<String> = machine_dirty
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        machine_dirty
            .iter()
            .any(|row| row["key"] == "nozzle_diameter#1")
    );
    for row in &machine_dirty {
        if row["key"].as_str().unwrap().starts_with("nozzle_diameter#") {
            assert!(
                row["variant"].is_null(),
                "nozzle_diameter has no variant list: {row}"
            );
        }
    }
    let requests: Vec<Value> = machine_dirty
        .iter()
        .filter(|row| row["key"].as_str().unwrap().starts_with("nozzle_diameter#"))
        .map(|row| {
            label_request(
                "machine",
                row["key"].as_str().unwrap(),
                &keys,
                &machine_config,
                true,
                true,
                "Extruder 1",
                "Basic information",
                "Nozzle diameter",
            )
        })
        .collect();
    let result = labels(&bin, &requests);
    assert_eq!(result[0]["category"], "Left Extruder", "{result:?}");
    assert_eq!(result[1]["category"], "Right Extruder", "{result:?}");

    let x1c = "Bambu Lab X1 Carbon 0.4 nozzle".to_owned();
    let x1c_config =
        serde_json::to_value(preset_config(&catalog, "machine", &x1c).unwrap()).unwrap();
    let x1c_dirty = rows(
        &catalog,
        "machine",
        &x1c,
        json!({"nozzle_diameter": ["0.6"]}),
    );
    let keys: Vec<String> = x1c_dirty
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    let requests: Vec<Value> = x1c_dirty
        .iter()
        .filter(|row| row["key"].as_str().unwrap().starts_with("nozzle_diameter#"))
        .map(|row| {
            label_request(
                "machine",
                row["key"].as_str().unwrap(),
                &keys,
                &x1c_config,
                false,
                true,
                "Extruder 1",
                "Basic information",
                "Nozzle diameter",
            )
        })
        .collect();
    let result = labels(&bin, &requests);
    assert!(
        result.iter().all(|out| out["category"] == "Left Extruder"),
        "{result:?}"
    );

    let five = "Prusa XL 5T 0.4 nozzle";
    let filtered = serde_json::to_value(handle.filter_compatible(five, None).unwrap()).unwrap();
    let five_machine = five.to_owned();
    let five_config =
        serde_json::to_value(preset_config(&catalog, "machine", &five_machine).unwrap()).unwrap();
    let five_dirty = rows(
        &catalog,
        "machine",
        &five_machine,
        json!({"nozzle_diameter": ["0.5", "0.5", "0.5", "0.5", "0.5"]}),
    );
    let keys: Vec<String> = five_dirty
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        five_dirty
            .iter()
            .any(|row| row["key"] == "nozzle_diameter#2"),
        "{keys:?}"
    );
    let row = five_dirty
        .iter()
        .find(|row| row["key"] == "nozzle_diameter#2")
        .unwrap();
    assert!(row["variant"].is_null());
    let request = label_request(
        "machine",
        "nozzle_diameter#2",
        &keys,
        &five_config,
        true,
        false,
        "Extruder 1",
        "Basic information",
        "Nozzle diameter",
    );
    let result = labels(&bin, &[request]);
    assert_eq!(result[0]["category"], "Extruder 3", "{result:?}");

    let filament_config =
        serde_json::to_value(preset_config(&catalog, "filament", &h2d_filament).unwrap()).unwrap();
    let filament_dirty = rows(
        &catalog,
        "filament",
        &h2d_filament,
        json!({"filament_density": ["1.3"]}),
    );
    assert!(!filament_dirty.is_empty());
    let keys: Vec<String> = filament_dirty
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    let requests: Vec<Value> = filament_dirty
        .iter()
        .map(|row| {
            label_request(
                "filament",
                row["key"].as_str().unwrap(),
                &keys,
                &filament_config,
                true,
                true,
                "Filament",
                "Basic information",
                "Density",
            )
        })
        .collect();
    let result = labels(&bin, &requests);
    for out in result {
        assert_eq!(out["group"], "Basic information");
        assert_eq!(out["label"], "Density");
    }
    let _ = filtered;
}
