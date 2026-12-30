//! Real-preset row metadata and labels against the pinned SettingsIndex/UnsavedChangesDialog rules.
use std::io::Write;
use std::process::{Command, Stdio};

use ares_core::{
    ConfigOverrides, PresetCatalogHandle, PresetRef, preset_change_rows, preset_config,
};
use serde_json::{Value, json};

use super::support::{real_catalog, real_presets};

struct LabelCase<'a> {
    kind: &'a str,
    key: &'a str,
    dirty: &'a [String],
    config: &'a Value,
    multiple: bool,
    bbl: bool,
    category: &'a str,
    group: &'a str,
    label: &'a str,
}

struct CaseSpec<'a> {
    kind: &'a str,
    config: &'a Value,
    multiple: bool,
    bbl: bool,
    category: &'a str,
    group: &'a str,
    label: &'a str,
    base: &'a str,
    extruder_page: bool,
}

fn rows(catalog: &str, kind: &str, name: &str, edits: Value) -> Vec<Value> {
    let overrides = ConfigOverrides::from_json(edits.to_string().as_bytes()).unwrap();
    let rows = preset_change_rows(catalog, PresetRef { kind, name }, &overrides).unwrap();
    serde_json::to_value(rows)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn request(case: &LabelCase<'_>) -> Value {
    let (variant_key, id_key) = match case.kind {
        "process" => ("print_extruder_variant", "print_extruder_id"),
        "filament" => ("filament_extruder_variant", "filament_extruder_id"),
        _ => ("printer_extruder_variant", "printer_extruder_id"),
    };
    json!({
        "mode": "label",
        "type": case.kind,
        "key": case.key,
        "dirty_options": case.dirty,
        "multiple_extruders": case.multiple,
        "bbl": case.bbl,
        "option": {"category": case.category, "group": case.group, "label": case.label},
        "config": {
            variant_key: case.config.get(variant_key).cloned().unwrap_or(json!([])),
            id_key: case.config.get(id_key).cloned().unwrap_or(json!([])),
        },
    })
}

fn labels(bin: &std::path::Path, cases: &[LabelCase<'_>]) -> Vec<Value> {
    let input: String = cases
        .iter()
        .map(|case| format!("{}\n", request(case)))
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

fn extruder_name(id: usize, bbl: bool) -> String {
    if bbl && id == 1 {
        "Left Extruder".to_owned()
    } else if bbl && id == 2 {
        "Right Extruder".to_owned()
    } else {
        format!("Extruder {id}")
    }
}

fn expected_category(
    row: &Value,
    base: &str,
    multiple: bool,
    bbl: bool,
    extruder_page: bool,
) -> String {
    if let Some(variant) = row["variant"].as_object() {
        let name = variant["name"].as_str().unwrap();
        let id = variant["extruder_id"].as_u64().map(|id| id as usize);
        let several = variant["several_on_extruder"].as_bool().unwrap();
        let ambiguous = variant["ambiguous"].as_bool().unwrap();
        let named = multiple && id.is_some_and(|id| id > 0);
        let label = if named {
            let extruder = extruder_name(id.unwrap(), bbl);
            if several {
                format!("{extruder} ({name})")
            } else {
                extruder
            }
        } else {
            name.to_owned()
        };
        if extruder_page && named {
            label
        } else if ambiguous {
            format!("{label}: {base}")
        } else {
            base.to_owned()
        }
    } else if let Some(index) = row["key"]
        .as_str()
        .and_then(|key| key.split_once('#'))
        .and_then(|(_, index)| index.parse::<usize>().ok())
    {
        if extruder_page {
            extruder_name(index + 1, bbl)
        } else {
            base.to_owned()
        }
    } else {
        base.to_owned()
    }
}

fn assert_rows(bin: &std::path::Path, rows: &[Value], spec: &CaseSpec<'_>) {
    let dirty: Vec<String> = rows
        .iter()
        .map(|row| row["key"].as_str().unwrap().to_owned())
        .collect();
    let cases: Vec<LabelCase<'_>> = rows
        .iter()
        .map(|row| LabelCase {
            kind: spec.kind,
            key: row["key"].as_str().unwrap(),
            dirty: &dirty,
            config: spec.config,
            multiple: spec.multiple,
            bbl: spec.bbl,
            category: spec.category,
            group: spec.group,
            label: spec.label,
        })
        .collect();
    let result = labels(bin, &cases);
    for (row, out) in rows.iter().zip(&result) {
        let expected =
            expected_category(row, spec.base, spec.multiple, spec.bbl, spec.extruder_page);
        assert_eq!(out["category"], expected, "row {row} original {out}");
        assert_eq!(out["group"], spec.group);
        assert_eq!(out["label"], spec.label);
    }
}

fn array_values(config: &Value, key: &str) -> Vec<String> {
    config[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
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
    let h2d_filament = presets
        .iter()
        .find(|(kind, _)| kind == "filament")
        .map(|(_, name)| name.clone())
        .expect("filament preset");

    let process_config =
        serde_json::to_value(preset_config(&catalog, "process", &h2d_process).unwrap()).unwrap();
    let speeds = array_values(&process_config, "outer_wall_speed");
    assert!(speeds.len() >= 3);
    let all_changed: Vec<String> = (0..speeds.len()).map(|i| (11 + i).to_string()).collect();
    let dirty = rows(
        &catalog,
        "process",
        &h2d_process,
        json!({"outer_wall_speed": all_changed}),
    );
    assert_rows(
        &bin,
        &dirty,
        &CaseSpec {
            kind: "process",
            config: &process_config,
            multiple: true,
            bbl: true,
            category: "Speed",
            group: "Speed",
            label: "Outer wall speed",
            base: "Speed",
            extruder_page: false,
        },
    );
    let mut second: Vec<String> = speeds.clone();
    second[1] = "77".to_owned();
    let dirty = rows(
        &catalog,
        "process",
        &h2d_process,
        json!({"outer_wall_speed": second}),
    );
    assert_eq!(dirty.len(), 1, "{dirty:?}");
    assert_eq!(dirty[0]["variant"]["ambiguous"], false);
    assert_eq!(dirty[0]["variant"]["several_on_extruder"], false);
    assert_rows(
        &bin,
        &dirty,
        &CaseSpec {
            kind: "process",
            config: &process_config,
            multiple: true,
            bbl: true,
            category: "Speed",
            group: "Speed",
            label: "Outer wall speed",
            base: "Speed",
            extruder_page: false,
        },
    );
    let mut first_third: Vec<String> = speeds.clone();
    first_third[0] = "71".to_owned();
    first_third[2] = "73".to_owned();
    let dirty = rows(
        &catalog,
        "process",
        &h2d_process,
        json!({"outer_wall_speed": first_third}),
    );
    assert_eq!(dirty.len(), 2, "{dirty:?}");
    assert_rows(
        &bin,
        &dirty,
        &CaseSpec {
            kind: "process",
            config: &process_config,
            multiple: true,
            bbl: true,
            category: "Speed",
            group: "Speed",
            label: "Outer wall speed",
            base: "Speed",
            extruder_page: false,
        },
    );

    let machine_config =
        serde_json::to_value(preset_config(&catalog, "machine", &h2d_machine).unwrap()).unwrap();
    let limits = array_values(&machine_config, "machine_max_acceleration_x");
    assert!(limits.len() >= 4);
    let limits_changed: Vec<String> = (0..limits.len()).map(|i| (9000 + i).to_string()).collect();
    let limit_dirty = rows(
        &catalog,
        "machine",
        &h2d_machine,
        json!({"machine_max_acceleration_x": limits_changed}),
    );
    assert!(limit_dirty.len() >= 4, "{limit_dirty:?}");
    assert_rows(
        &bin,
        &limit_dirty,
        &CaseSpec {
            kind: "machine",
            config: &machine_config,
            multiple: true,
            bbl: true,
            category: "Motion ability",
            group: "Motion ability",
            label: "Max acceleration X",
            base: "Motion ability",
            extruder_page: false,
        },
    );

    let machine_dirty = rows(
        &catalog,
        "machine",
        &h2d_machine,
        json!({"nozzle_diameter": ["0.5", "0.5"]}),
    );
    for row in &machine_dirty {
        if row["key"].as_str().unwrap().starts_with("nozzle_diameter#") {
            assert!(
                row["variant"].is_null(),
                "nozzle_diameter has no variant list: {row}"
            );
        }
    }
    assert_rows(
        &bin,
        &machine_dirty,
        &CaseSpec {
            kind: "machine",
            config: &machine_config,
            multiple: true,
            bbl: true,
            category: "Extruder 1",
            group: "Basic information",
            label: "Nozzle diameter",
            base: "Extruder 1",
            extruder_page: true,
        },
    );

    let x1c = "Bambu Lab X1 Carbon 0.4 nozzle".to_owned();
    let x1c_config =
        serde_json::to_value(preset_config(&catalog, "machine", &x1c).unwrap()).unwrap();
    let x1c_dirty = rows(
        &catalog,
        "machine",
        &x1c,
        json!({"nozzle_diameter": ["0.6"]}),
    );
    assert_rows(
        &bin,
        &x1c_dirty,
        &CaseSpec {
            kind: "machine",
            config: &x1c_config,
            multiple: false,
            bbl: true,
            category: "Extruder 1",
            group: "Basic information",
            label: "Nozzle diameter",
            base: "Extruder 1",
            extruder_page: true,
        },
    );

    let five = "Prusa XL 5T 0.4 nozzle";
    let five_config =
        serde_json::to_value(preset_config(&catalog, "machine", five).unwrap()).unwrap();
    let five_dirty = rows(
        &catalog,
        "machine",
        five,
        json!({"nozzle_diameter": ["0.5", "0.5", "0.5", "0.5", "0.5"]}),
    );
    assert_rows(
        &bin,
        &five_dirty,
        &CaseSpec {
            kind: "machine",
            config: &five_config,
            multiple: true,
            bbl: false,
            category: "Extruder 1",
            group: "Basic information",
            label: "Nozzle diameter",
            base: "Extruder 1",
            extruder_page: true,
        },
    );

    let filament_config =
        serde_json::to_value(preset_config(&catalog, "filament", &h2d_filament).unwrap()).unwrap();
    let filament_dirty = rows(
        &catalog,
        "filament",
        &h2d_filament,
        json!({"filament_density": ["1.3"]}),
    );
    assert!(!filament_dirty.is_empty());
    assert_rows(
        &bin,
        &filament_dirty,
        &CaseSpec {
            kind: "filament",
            config: &filament_config,
            multiple: true,
            bbl: true,
            category: "Filament",
            group: "Basic information",
            label: "Density",
            base: "Filament",
            extruder_page: false,
        },
    );
}
