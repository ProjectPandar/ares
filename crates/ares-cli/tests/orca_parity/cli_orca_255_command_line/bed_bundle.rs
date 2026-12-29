#![cfg(unix)]
//! `OrcaSlicer.cpp:3374-3395`: default bed type only from the data-folder
//! preset bundle's vendors (`DATADIR/system`).

use std::{ffi::OsString, fs, os::unix::fs::symlink};

use crate::{OrcaRunner, case_support::cli_no_check::gcode, runner::repo_root};

use super::{Case, compare_header, joined};

const CUBE: &str = "tests/parity/cube10.stl";

#[test]
fn default_bed_type_uses_only_data_folder_vendors() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("BBL/process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let stl = repo_root().join(CUBE);
    for (label, vendors) in [
        ("bundle-bbl", &["BBL", "OrcaFilamentLibrary"][..]),
        ("bundle-other", &["Creality", "OrcaFilamentLibrary"][..]),
        ("bundle-empty", &[][..]),
        ("bundle-missing", &[][..]),
    ] {
        let case = Case::new(label);
        let system = case.root.join("datadir/system");
        if label != "bundle-missing" {
            fs::create_dir_all(&system).unwrap();
        }
        for vendor in vendors {
            symlink(profiles.join(vendor), system.join(vendor)).unwrap();
            symlink(
                profiles.join(format!("{vendor}.json")),
                system.join(format!("{vendor}.json")),
            )
            .unwrap();
        }
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            case.root.join("datadir").into_os_string(),
            "--load-settings".into(),
            joined(&[machine.clone(), process.clone()]),
            "--load-filaments".into(),
            filament.clone().into_os_string(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            stl.clone().into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&argv, true);
        compare_header(
            &gcode(&native_cwd),
            &gcode(&ares_cwd),
            "curr_bed_type",
            &case.root,
        );
    }
    let complete = flatten_machine(&profiles, "Bambu Lab X1 Carbon 0.4 nozzle");
    let case = Case::new("complete-without-inherits");
    let system = case.root.join("datadir/system");
    fs::create_dir_all(&system).unwrap();
    for vendor in ["BBL", "OrcaFilamentLibrary"] {
        symlink(profiles.join(vendor), system.join(vendor)).unwrap();
        symlink(
            profiles.join(format!("{vendor}.json")),
            system.join(format!("{vendor}.json")),
        )
        .unwrap();
    }
    let machine = case.write_json("machine.json", &complete);
    let argv: Vec<OsString> = vec![
        "--datadir".into(),
        case.root.join("datadir").into_os_string(),
        "--load-settings".into(),
        joined(&[machine, process]),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        stl.into_os_string(),
    ];
    let (native_cwd, ares_cwd) = case.compare(&argv, true);
    compare_header(
        &gcode(&native_cwd),
        &gcode(&ares_cwd),
        "curr_bed_type",
        &case.root,
    );
}

pub(super) fn flatten_machine(profiles: &std::path::Path, name: &str) -> serde_json::Value {
    fn find(dir: &std::path::Path, name: &str) -> Option<serde_json::Value> {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find(&path, name) {
                    return Some(found);
                }
            } else if path.extension().is_some_and(|ext| ext == "json") {
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap_or_default();
                if value.get("name").and_then(serde_json::Value::as_str) == Some(name) {
                    return Some(value);
                }
            }
        }
        None
    }
    let mut preset = find(&profiles.join("BBL"), name).expect("BBL machine preset");
    let parent = preset
        .get("inherits")
        .and_then(serde_json::Value::as_str)
        .filter(|parent| !parent.is_empty())
        .map(|parent| flatten_machine(profiles, parent))
        .unwrap_or_else(|| serde_json::json!({}));
    let mut merged = parent.as_object().cloned().unwrap_or_default();
    merged.extend(preset.as_object_mut().unwrap().clone());
    merged.remove("inherits");
    serde_json::Value::Object(merged)
}
