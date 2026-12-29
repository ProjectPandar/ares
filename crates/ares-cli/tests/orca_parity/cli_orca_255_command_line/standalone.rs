#![cfg(unix)]
//! Standalone filament presets: missing per-filament vectors and flattened
//! multi-nozzle presets.

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use crate::{OrcaRunner, case_support::cli_no_check::gcode, runner::repo_root};

use super::{Case, compare_header, joined};

const CUBE: &str = "tests/parity/cube10.stl";

#[test]
fn standalone_filament_presets_without_diameter_or_support_match_native() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let case = Case::new("standalone-filament");
    let machine = json!({
        "type": "machine", "from": "User", "name": "Standalone CLI machine",
        "printable_area": ["0x0", "200x0", "200x200", "0x200"],
        "printable_height": "100", "layer_change_gcode": "G92 E0",
        "enable_long_retraction_when_cut": "2", "long_retractions_when_cut": ["1"],
        "retraction_distances_when_cut": ["18"], "nozzle_volume": ["107"]
    });
    let process = json!({"type": "process", "from": "User", "name": "Standalone CLI process"});
    let empty = json!({"type": "filament", "from": "User", "name": "Standalone empty filament"});
    let full = json!({
        "type": "filament", "from": "User", "name": "Standalone full filament",
        "filament_diameter": ["1.75"], "filament_is_support": ["1"],
        "filament_colour": ["#FF0000"]
    });
    let long_retraction = json!({
        "type": "filament", "from": "User", "name": "Standalone long retraction filament",
        "filament_diameter": ["1.75"],
        "filament_long_retractions_when_cut": ["1"],
        "filament_retraction_distances_when_cut": ["18"]
    });
    let no_distance = json!({
        "type": "filament", "from": "User", "name": "Standalone long retraction without distance",
        "filament_long_retractions_when_cut": ["1"]
    });
    let machine = case.write_json("machine.json", &machine);
    let process = case.write_json("process.json", &process);
    let empty = case.write_json("filament.json", &empty);
    let full = case.write_json("filament_full.json", &full);
    let long_retraction = case.write_json("filament_lr.json", &long_retraction);
    let no_distance = case.write_json("filament_lr_nodist.json", &no_distance);
    let stl = repo_root().join(CUBE);
    for (label, filaments) in [
        ("empty-empty", vec![&empty, &empty]),
        ("empty-full", vec![&empty, &full]),
        ("full-empty", vec![&full, &empty]),
        (
            "long-retraction",
            vec![&long_retraction, &no_distance, &empty],
        ),
    ] {
        let case = Case::new(label);
        let machine = case.write("machine.json", fs::read(&machine).unwrap().as_slice());
        let process = case.write("process.json", fs::read(&process).unwrap().as_slice());
        let filaments: Vec<_> = filaments
            .iter()
            .map(|path| {
                case.write(
                    path.file_name().unwrap().to_str().unwrap(),
                    fs::read(path).unwrap().as_slice(),
                )
            })
            .collect();
        let argv: Vec<OsString> = vec![
            "--load-settings".into(),
            joined(&[machine, process]),
            "--load-filaments".into(),
            joined(&filaments),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            stl.clone().into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&argv, true);
        let native = gcode(&native_cwd);
        let ares = gcode(&ares_cwd);
        for key in [
            "flush_volumes_matrix",
            "nozzle_volume_type",
            "filament_diameter",
            "filament_is_support",
        ] {
            compare_header(&native, &ares, key, &case.root);
        }
    }
}

fn flatten_profile(profiles: &Path, name: &str) -> Value {
    fn find(dir: &Path, name: &str) -> Option<Value> {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if let Some(found) = find(&path, name) {
                    return Some(found);
                }
            } else if path.extension().is_some_and(|ext| ext == "json") {
                let bytes = fs::read(&path).unwrap();
                let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                if value.get("name").and_then(Value::as_str) == Some(name) {
                    return Some(value);
                }
            }
        }
        None
    }
    let find_vendor = |vendor: &str| find(&profiles.join(vendor), name);
    let mut preset = find_vendor("Snapmaker")
        .or_else(|| find_vendor("OrcaFilamentLibrary"))
        .expect("profile present");
    let merged = preset
        .get("inherits")
        .and_then(Value::as_str)
        .map_or_else(|| json!({}), |parent| flatten_profile(profiles, parent));
    let mut result = merged.as_object().cloned().unwrap_or_default();
    result.extend(preset.as_object_mut().unwrap().clone());
    result.remove("inherits");
    Value::Object(result)
}

#[test]
fn standalone_multi_nozzle_presets_resolve_flush_columns_like_native() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    for (label, types) in [
        ("no-extruder-type", None),
        ("short-extruder-type", Some(vec!["Direct Drive"])),
        ("full-extruder-type", Some(vec!["Direct Drive"; 4])),
        ("unlisted-variant", Some(vec!["Bowden"; 4])),
    ] {
        let case = Case::new(label);
        let mut machine = flatten_profile(&profiles, "Snapmaker U1 (0.4 nozzle)");
        if let Some(types) = types {
            machine["extruder_type"] = json!(types);
        }
        let ids = machine["printer_extruder_id"].as_array().unwrap();
        let first = ids[0].clone();
        let datasets: Vec<String> = ids
            .iter()
            .map(|id| if *id == first { "1" } else { "2" }.to_owned())
            .collect();
        machine["nozzle_flush_dataset"] = json!(datasets);
        let process = flatten_profile(&profiles, "0.20 Standard @Snapmaker U1 (0.4 nozzle)");
        let filament = flatten_profile(&profiles, "Generic PLA @U1 0.4 nozzle");
        let machine = case.write_json("machine.json", &machine);
        let process = case.write_json("process.json", &process);
        let filament = case.write_json("filament.json", &filament);
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            case.root.join("datadir").into_os_string(),
            "--load-settings".into(),
            joined(&[machine, process]),
            "--load-filaments".into(),
            joined(&[filament.clone(), filament]),
            "--filament-colour".into(),
            "#FFFFFF;#000000".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            "--export-3mf".into(),
            "project.3mf".into(),
            repo_root().join(CUBE).into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&argv, true);
        let native = gcode(&native_cwd);
        let ares = gcode(&ares_cwd);
        compare_header(&native, &ares, "flush_volumes_matrix", &case.root);
        assert!(
            ares_cwd.join("out/project.3mf").is_file(),
            "{:?}",
            case.root
        );
    }
}
