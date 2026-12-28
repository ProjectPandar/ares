#![cfg(unix)]
//! Second-round preset/project JSON reader cases (`Config.cpp:875-1171`).

use std::fs;

use serde_json::{Value, json};

use crate::OrcaRunner;

use super::todo649_support::{
    Case, PRESET_TEMPLATE, PROJECT_TEMPLATE, rewrite_project, run_both, runner, write_presets,
};

fn project_case(runner: &OrcaRunner, label: &str, key: &str, value: Value) -> Case {
    let bytes = rewrite_project(key, &value);
    run_both(
        label,
        runner,
        move |root| fs::write(root.join("in.3mf"), bytes).unwrap(),
        PROJECT_TEMPLATE,
    )
}

fn preset_case(
    runner: &OrcaRunner,
    label: &str,
    patch: impl FnOnce(&mut Value, &mut Value, &mut Value),
) -> Case {
    run_both(
        label,
        runner,
        |root| write_presets(root, patch),
        PRESET_TEMPLATE,
    )
}

fn warnings(root: &std::path::Path) -> Vec<Value> {
    let report: Value =
        serde_json::from_slice(&fs::read(root.join("ares-out/result.json")).unwrap()).unwrap();
    report["warnings"].as_array().cloned().unwrap_or_default()
}

#[test]
fn project_metadata_and_nested_array_reader_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, key, value) in [
        ("from-list", "from", json!([1, 2])),
        ("from-number", "from", json!(1)),
        ("name-number", "name", json!(1)),
        ("version-number", "version", json!(7)),
        ("version-list", "version", json!([1, 2])),
        ("enable-support-nested-empty", "enable_support", json!([[]])),
        ("curr-bed-type-empty", "curr_bed_type", json!([])),
        ("curr-bed-type-nested", "curr_bed_type", json!([["x"]])),
        ("density-nested-empty", "sparse_infill_density", json!([[]])),
        (
            "different-settings-nested",
            "different_settings_to_system",
            json!([["1", "2"], ["3"]]),
        ),
    ] {
        let case = project_case(&runner, label, key, value);
        let settings: Value =
            serde_json::from_slice(&fs::read(case.root.join("ares-s.json")).unwrap()).unwrap();
        match label {
            "enable-support-nested-empty" => {
                let entries = warnings(&case.root);
                assert!(entries.iter().any(|entry| {
                    entry["class"] == "config_value_substituted"
                        && entry["key"] == "enable_support"
                        && entry["old_value"] == ""
                        && entry["new_value"] == "0"
                }));
            }
            "curr-bed-type-empty" | "curr-bed-type-nested" => {
                let entries = warnings(&case.root);
                assert!(entries.iter().any(|entry| {
                    entry["class"] == "config_value_substituted"
                        && entry["key"] == "curr_bed_type"
                        && entry["new_value"] == "Cool Plate"
                }));
            }
            "different-settings-nested" => {
                assert_eq!(
                    settings["different_settings_to_system"],
                    json!(["", "2"]),
                    "{:?}",
                    case.root
                );
            }
            "version-number" | "version-list" => {
                assert!(
                    settings["thumbnails"]
                        .as_str()
                        .is_some_and(|value| value.ends_with(",300x300/PNG")),
                    "{:?}",
                    case.root
                );
            }
            _ => {}
        }
    }
}

#[test]
fn preset_metadata_inherits_and_compatible_printers_match_native() {
    let Some(runner) = runner() else {
        return;
    };
    // `sanitize_preset_document` load failures are silent CLI_CONFIG_FILE_ERROR.
    let case = preset_case(&runner, "preset-name-type", |_, process, _| {
        process["name"] = json!(1);
    });
    assert_eq!(case.native_code, Some(251));
    let case = preset_case(&runner, "preset-filament-id-type", |_, _, pla| {
        pla["filament_id"] = json!(1);
    });
    assert_eq!(case.native_code, Some(251));
    for (label, value) in [
        ("inherits-number", json!(1)),
        ("inherits-bool", json!(true)),
        ("inherits-object", json!({"a": 1})),
        ("inherits-empty", json!([])),
        ("inherits-nested-empty", json!([[]])),
    ] {
        let case = preset_case(&runner, label, |machine, _, _| {
            machine["inherits"] = value.clone();
        });
        assert_eq!(case.native_code, Some(0), "{label}");
    }
    for (label, mutate) in [
        ("process-compatible-printers-nested", 0usize),
        ("pla-compatible-printers-nested", 1usize),
    ] {
        let case = preset_case(&runner, label, |_, process, pla| {
            let target = if mutate == 0 { process } else { pla };
            target["compatible_printers"] = json!([["1", "2"], ["3"]]);
        });
        assert_eq!(case.native_code, Some(251), "{label}");
    }
}

#[test]
fn preset_substitution_warnings_reach_result_json_like_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, key) in [
        ("preset-gcode-flavor", "gcode_flavor"),
        ("preset-infill-pattern", "sparse_infill_pattern"),
        ("preset-enable-support-empty", "enable_support"),
        ("preset-enable-support-nested-empty", "enable_support"),
    ] {
        let case = match label {
            "preset-gcode-flavor" => preset_case(&runner, label, |machine, _, _| {
                machine["gcode_flavor"] = json!(["1", "2"]);
            }),
            "preset-infill-pattern" => preset_case(&runner, label, |_, process, _| {
                process["sparse_infill_pattern"] = json!(["1", "2"]);
            }),
            "preset-enable-support-empty" => preset_case(&runner, label, |_, process, _| {
                process["enable_support"] = json!([]);
            }),
            _ => preset_case(&runner, label, |_, process, _| {
                process["enable_support"] = json!([[]]);
            }),
        };
        assert_eq!(case.native_code, Some(0), "{label}");
        let entries = warnings(&case.root);
        assert!(
            entries.iter().any(|entry| {
                entry["class"] == "config_value_substituted" && entry["key"] == key
            }),
            "{label}: {entries:?}; {:?}",
            case.root
        );
    }
}
