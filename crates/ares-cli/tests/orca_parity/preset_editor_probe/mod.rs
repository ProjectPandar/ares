#![cfg(target_os = "linux")]
//! Upstream Preset.cpp oracle parity for the generic preset editor
//! (`ARES_ORCA_PRESET_EDITOR_PROBE_BIN`): random edits on real machine,
//! filament and process presets of several vendors (including the two-nozzle
//! BBL H2D), plus SavePresetDialog name checks and delete rules.

mod row_labels;
mod support;
use support::*;

use ares_core::{
    ConfigOverrides, PresetCatalogHandle, PresetSaveOptions, ProfileKind, preset_check_name,
    preset_config, preset_dirty_options_deep, preset_save_as_with_options,
};
use serde_json::{Value, json};

#[test]
fn dirty_options_match_upstream_on_real_vendor_presets() {
    let Some(bin) = probe_bin() else {
        return;
    };
    let catalog_json = real_catalog();
    let handle = PresetCatalogHandle::from_json(&catalog_json).unwrap();
    let presets = real_presets(&handle, &catalog_json);
    let mut rng = Rng(0x9e3779b97f4a7c15);
    for (kind, name) in &presets {
        let config =
            serde_json::to_value(preset_config(&catalog_json, kind, name).unwrap()).unwrap();
        if kind == "process" && name.contains("H2D") {
            assert!(config["print_extruder_variant"].as_array().unwrap().len() > 1);
        }
        for _ in 0..3 {
            let (key, override_value, edited) = random_edit(
                &config,
                if kind == "machine" {
                    ProfileKind::Machine
                } else if kind == "filament" {
                    ProfileKind::Filament
                } else {
                    ProfileKind::Process
                },
                &mut rng,
            );
            let overrides_json = json!({ &key: override_value }).to_string();
            let overrides = ConfigOverrides::from_json(overrides_json.as_bytes()).unwrap();
            for deep in [true, false] {
                let mut actual =
                    preset_dirty_options_deep(&catalog_json, kind, name, &overrides, deep).unwrap();
                let expected = run_probe(
                    &bin,
                    &json!({"command": "dirty", "type": kind, "deep": deep, "edited": edited, "reference": config}),
                );
                let mut expected: Vec<String> = serde_json::from_value(expected).unwrap();
                actual.sort();
                expected.sort();
                assert_eq!(actual, expected, "{kind} {name} {key} deep={deep}");
            }
        }
    }
}

fn preset_entry(catalog_json: &str, kind: &str, name: &str, system: bool) -> Value {
    let config = serde_json::to_value(preset_config(catalog_json, kind, name).unwrap()).unwrap();
    json!({"name": name, "config": config, "system": system, "version": "2.5.5.0", "compatible": true})
}

fn chain_entries(catalog_json: &str, kind: &str, name: &str, system: bool) -> Vec<Value> {
    let mut entries = Vec::new();
    let config = serde_json::to_value(preset_config(catalog_json, kind, name).unwrap()).unwrap();
    if let Some(parent) = config
        .get("inherits")
        .and_then(Value::as_str)
        .filter(|parent| !parent.is_empty() && *parent != name)
    {
        entries.extend(chain_entries(catalog_json, kind, parent, true));
    }
    entries.push(preset_entry(catalog_json, kind, name, system));
    entries
}

#[test]
fn save_as_matches_upstream_save_current_preset_on_real_presets() {
    let Some(bin) = probe_bin() else {
        return;
    };
    let catalog_json = real_catalog();
    let handle = PresetCatalogHandle::from_json(&catalog_json).unwrap();
    let presets = real_presets(&handle, &catalog_json);
    let mut rng = Rng(0x123456789abcdef);
    for (kind, name) in presets.iter().step_by(3) {
        let config =
            serde_json::to_value(preset_config(&catalog_json, kind, name).unwrap()).unwrap();
        let (key, override_value, edited) = random_edit(&config, ProfileKind::Process, &mut rng);
        let overrides_json = json!({ &key: override_value }).to_string();
        let overrides = ConfigOverrides::from_json(overrides_json.as_bytes()).unwrap();
        let version = handle
            .preset_version(
                if kind == "machine" {
                    ProfileKind::Machine
                } else if kind == "filament" {
                    ProfileKind::Filament
                } else {
                    ProfileKind::Process
                },
                name,
            )
            .unwrap_or_else(|| "2.5.5.0".to_owned());
        let mut entries = chain_entries(&catalog_json, kind, name, true);
        entries.last_mut().unwrap()["version"] = json!(version);
        for (label, detach, project) in [
            ("copy", false, false),
            ("detached", true, false),
            ("project", false, true),
        ] {
            let new_name = format!("Probe {label} {kind}");
            let options = PresetSaveOptions {
                detach,
                save_to_project: project,
                ..Default::default()
            };
            let actual = preset_save_as_with_options(
                &catalog_json,
                ares_core::PresetRef { kind, name },
                &new_name,
                &overrides,
                &options,
            )
            .unwrap();
            let actual: Value = serde_json::from_slice(&actual).unwrap();
            let expected = run_probe(
                &bin,
                &json!({
                    "command": "save", "type": kind, "selected": name, "new_name": new_name,
                    "detach": detach, "save_to_project": project, "presets": entries,
                    "edited": edited
                }),
            );
            let expected = &expected["saved"];
            assert_eq!(actual, *expected, "{kind} {name} {label}");
        }
    }
}

#[test]
fn name_check_matches_upstream_check_preset_name() {
    let Some(bin) = probe_bin() else {
        return;
    };
    let catalog_json = synthetic_catalog().to_string();
    let presets = vec![
        json!({"name": "Printer", "system": false, "config": {}}),
        json!({"name": "Sys Proc", "system": false, "config": {}}),
        json!({"name": "User Proc", "system": false, "config": {}}),
        json!({"name": "Alias Proc", "system": false, "alias": "Alias Name", "config": {}}),
        json!({"name": "Incompat Proc", "system": false, "compatible": false, "config": {}}),
        json!({"name": "Hidden Alias Source", "system": false, "compatible": false, "alias": "Hidden Alias", "config": {}}),
    ];
    let names = [
        "Fresh",
        "bad/name",
        "Copy (modified)",
        "Default Setting",
        "Sys Proc",
        "User Proc",
        "",
        "bad\tname",
        "CON.json",
        " Start",
        "End ",
        "Alias Name",
        "Incompat Proc",
        "Hidden Alias",
        &"a".repeat(151),
    ];
    for name in names {
        for selected in ["", "Sys Proc", "User Proc"] {
            let actual = preset_check_name(
                &catalog_json,
                "process",
                name,
                (!selected.is_empty()).then_some(selected),
                Some(r#"{"printer":"Printer"}"#),
            )
            .unwrap();
            let expected = run_probe(
                &bin,
                &json!({
                    "command": "name", "type": "process", "name": name,
                    "selected": selected, "presets": presets
                }),
            );
            assert_eq!(
                serde_json::to_value(actual.status).unwrap(),
                expected["status"],
                "{name:?} {selected:?}"
            );
            assert_eq!(
                actual.message,
                expected["message"].as_str().unwrap(),
                "{name:?} {selected:?}"
            );
        }
    }
}

#[test]
fn delete_matches_upstream_delete_current_preset() {
    let Some(bin) = probe_bin() else {
        return;
    };
    let catalog_json = synthetic_catalog().to_string();
    let mut child = synthetic_catalog();
    child["imports"][0]["profiles"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "type": "process", "name": "Child", "print_settings_id": "Child", "version": "2.5.5.0",
            "from": "User", "inherits": "User Proc"
        }));
    let mut root_child = synthetic_catalog();
    root_child["imports"][0]["profiles"].as_array_mut().unwrap().push(json!({
        "type": "process", "name": "User Root", "print_settings_id": "User Root", "version": "2.5.5.0",
        "from": "User", "layer_height": "0.25"
    }));
    root_child["imports"][0]["profiles"].as_array_mut().unwrap().push(json!({
        "type": "process", "name": "Root Child", "print_settings_id": "Root Child", "version": "2.5.5.0",
        "from": "User", "inherits": "User Root"
    }));
    for (input, selected) in [
        (&catalog_json, "Sys Proc"),
        (&catalog_json, "User Proc"),
        (&child.to_string(), "User Proc"),
        (&root_child.to_string(), "User Root"),
    ] {
        let handle = PresetCatalogHandle::from_json(input).unwrap();
        let parsed: Value = serde_json::from_str(input).unwrap();
        let presets: Vec<Value> = parsed["imports"][0]["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|profile| {
                json!({
                    "name": profile["name"],
                    "system": profile["type"] == "machine" && false,
                    "config": profile["inherits"].as_str().map_or(json!({}), |inherits| json!({"inherits": inherits}))
                })
            })
            .collect();
        let expected = run_probe(
            &bin,
            &json!({"command": "delete", "type": "process", "selected": selected, "presets": presets}),
        );
        let actual = ares_core::preset_can_delete(input, "process", selected).unwrap();
        assert_eq!(actual, expected["removed"].as_bool().unwrap(), "{selected}");
        let mut handle = handle;
        assert_eq!(
            handle
                .delete_preset(ProfileKind::Process, selected)
                .unwrap(),
            actual,
            "{selected}"
        );
    }
}
