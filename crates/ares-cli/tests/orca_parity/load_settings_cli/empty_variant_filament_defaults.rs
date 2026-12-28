//! Empty list of a `filament_options_with_variant` option in a loaded filament
//! file takes its registered `PrintConfigDef` default per variant
//! (`OrcaSlicer.cpp:3753-3759`, `Config.hpp:563-566`; ARD-0131).
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};

use crate::native_wall_clock::result_comparison_bytes;

use super::project_preset_support::{
    artifact_root, compare_output, compare_settings_json, native_environment, presets, repo, run,
};

fn base_filament(index: usize) -> Map<String, Value> {
    let raw = fs::read(presets().join(format!("filament_{index}.json"))).unwrap();
    let Value::Object(map) = serde_json::from_slice(&raw).unwrap() else {
        panic!("filament fixture must be an object");
    };
    map
}

fn write_filament(root: &Path, name: &str, index: usize, set: &[(&str, Value)]) -> String {
    let mut map = base_filament(index);
    map.insert("name".to_owned(), Value::String(name.to_owned()));
    for (key, value) in set {
        map.insert((*key).to_owned(), value.clone());
    }
    let path = root.join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
    )
    .unwrap();
    path.to_str().unwrap().to_owned()
}

fn compare_export(root: &Path, files: &[String], project: &Path) {
    let args = vec![
        "--load-filaments".to_owned(),
        files.join(";"),
        "--export-settings".to_owned(),
        "out/settings.json".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let native = run(root, "native", &args, project);
    let ares = run(root, "ares", &args, project);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(root, &native, &ares, &[]);
    compare_settings_json(
        root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

fn machine_process_arg() -> String {
    let dir = presets();
    format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    )
}

fn stl_args(files: &[String], root: &Path, slice: bool) -> (Vec<String>, PathBuf) {
    let cube = presets().join("cube10.stl");
    let ids = (1..=files.len())
        .map(|slot| slot.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let mut args = vec![
        "--load-settings".to_owned(),
        machine_process_arg(),
        "--load-filaments".to_owned(),
        files.join(";"),
        "--load-filament-ids".to_owned(),
        ids,
        "--export-settings".to_owned(),
        "out/settings.json".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    if slice {
        args.extend([
            "--slice".to_owned(),
            "0".to_owned(),
            "--arrange".to_owned(),
            "1".to_owned(),
        ]);
    }
    // `run` appends the final positional input. Extra copies produce the
    // requested STL input count.
    for _ in 1..files.len() {
        args.push(cube.to_str().unwrap().to_owned());
    }
    let _ = root;
    (args, cube)
}

#[test]
fn stl_empty_variant_lists_in_second_file_match_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-stl-second-");
    let f1 = write_filament(&root, "f1.json", 1, &[]);
    let f2 = write_filament(
        &root,
        "f2.json",
        2,
        &[
            ("nozzle_temperature", json!([])),
            ("nozzle_temperature_initial_layer", json!([""])),
            ("filament_wipe", json!([])),
            ("filament_retract_when_changing_layer", json!([""])),
            ("filament_z_hop_types", json!([])),
            ("volumetric_speed_coefficients", json!([])),
            ("adaptive_pressure_advance_model", json!([])),
        ],
    );
    let (args, model) = stl_args(&[f1, f2], &root, true);
    let native = run(&root, "native", &args, &model);
    let ares = run(&root, "ares", &args, &model);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(&root, &native, &ares, &["out/plate_1.gcode"]);
    compare_settings_json(
        &root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

#[test]
fn stl_empty_variant_lists_first_file_and_multiple_variants_match_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-stl-variants-");
    let f1 = write_filament(
        &root,
        "f1.json",
        1,
        &[
            (
                "filament_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive High Flow"]),
            ),
            ("nozzle_temperature", json!([])),
            ("filament_wipe", json!([""])),
        ],
    );
    let f2 = write_filament(&root, "f2.json", 2, &[]);
    let (args, model) = stl_args(&[f1, f2], &root, false);
    let native = run(&root, "native", &args, &model);
    let ares = run(&root, "ares", &args, &model);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(&root, &native, &ares, &[]);
    compare_settings_json(
        &root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

#[test]
fn stl_three_loaded_filament_files_match_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-stl-three-");
    let f1 = write_filament(&root, "f1.json", 1, &[]);
    let f2 = write_filament(
        &root,
        "f2.json",
        2,
        &[
            (
                "filament_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive High Flow"]),
            ),
            ("nozzle_temperature", json!([])),
        ],
    );
    let f3 = write_filament(&root, "f3.json", 1, &[("filament_wipe", json!([""]))]);
    let (args, model) = stl_args(&[f1, f2, f3], &root, false);
    let native = run(&root, "native", &args, &model);
    let ares = run(&root, "ares", &args, &model);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(&root, &native, &ares, &[]);
    compare_settings_json(
        &root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

#[test]
fn saved_project_empty_variant_lists_match_native_including_diff_columns() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-saved-two-");
    let f1 = write_filament(&root, "f1.json", 1, &[("filament_wipe", json!([]))]);
    let f2 = write_filament(
        &root,
        "f2.json",
        2,
        &[
            ("nozzle_temperature", json!([])),
            ("nozzle_temperature_initial_layer", json!([""])),
            ("filament_retract_when_changing_layer", json!([""])),
            ("filament_z_hop_types", json!([])),
            ("volumetric_speed_coefficients", json!([])),
            ("adaptive_pressure_advance_model", json!([])),
        ],
    );
    let project = repo().join("tests/parity/belt-placement/two-part-petg.3mf");
    let args = vec![
        "--load-filaments".to_owned(),
        format!("{f1};{f2}"),
        "--export-settings".to_owned(),
        "out/settings.json".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let native = run(&root, "native", &args, &project);
    let ares = run(&root, "ares", &args, &project);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(&root, &native, &ares, &[]);
    let expected = native.3.join("out/settings.json");
    let native_json: Value = serde_json::from_slice(&fs::read(&expected).unwrap()).unwrap();
    assert_eq!(
        native_json["different_settings_to_system"],
        json!(["enable_prime_tower;brim_type", "", "", ""]),
        "test fixture must exercise the exported diff columns: {root:?}"
    );
    compare_settings_json(&root, &expected, &ares.3.join("out/settings.json"));
}

#[test]
fn saved_project_three_loaded_files_match_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-saved-three-");
    let f1 = write_filament(&root, "f1.json", 1, &[]);
    let f2 = write_filament(
        &root,
        "f2.json",
        2,
        &[
            (
                "filament_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive High Flow"]),
            ),
            ("nozzle_temperature", json!([])),
        ],
    );
    let f3 = write_filament(&root, "f3.json", 1, &[("filament_wipe", json!([]))]);
    let project = repo().join("tests/parity/auto-brim-object-adhesion/auto_brim-pla.3mf");
    compare_export(&root, &[f1, f2, f3], &project);
}

const SINGLE_FILE_KEYS: [&str; 7] = [
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "additional_cooling_fan_speed",
    "during_print_exhaust_fan_speed",
    "complete_print_exhaust_fan_speed",
    "filament_wipe",
    "filament_retract_when_changing_layer",
];

fn compare_single_file(root: &Path, key: &str, value: Value) {
    let fixture = repo().join("tests/parity/bbl-explicit-settings");
    let machine = fixture.join("machine.json");
    let process = fixture.join("process.json");
    let pla = fixture.join("pla.json");
    let mut fields: Map<String, Value> = serde_json::from_slice(&fs::read(&pla).unwrap()).unwrap();
    fields.insert(key.to_owned(), value);
    let case = root.join(key);
    fs::create_dir_all(&case).unwrap();
    let filament = case.join("pla.json");
    fs::write(
        &filament,
        serde_json::to_vec_pretty(&Value::Object(fields)).unwrap(),
    )
    .unwrap();
    let args = vec![
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
        "--load-filaments".to_owned(),
        filament.to_str().unwrap().to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let project = repo().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    let native = run(root, "native", &args, &project);
    let ares = run(root, "ares", &args, &project);
    assert_eq!(native.0, Some(0), "{key}: native exit: {case:?}");
    compare_output(&case, &native, &ares, &["out/plate_1.gcode"]);
    let native_result = fs::read(native.3.join("out/result.json")).unwrap();
    let ares_result = fs::read(ares.3.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_result) == result_comparison_bytes(&native_result),
        "{key}: result.json differs: {case:?}"
    );
}

#[test]
fn saved_project_single_file_one_empty_string_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-single-string-");
    for key in SINGLE_FILE_KEYS {
        compare_single_file(&root, key, json!([""]));
    }
}

#[test]
fn saved_project_single_file_empty_list_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-variant-single-list-");
    for key in SINGLE_FILE_KEYS {
        compare_single_file(&root, key, json!([]));
    }
}
