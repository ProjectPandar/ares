#![cfg(unix)]
//! `Preset.cpp:1030-1043`: default bed model ids come from the first vendor by name.

use std::{ffi::OsString, fs, os::unix::fs::symlink};

use crate::{OrcaRunner, case_support::cli_no_check::gcode, runner::repo_root};

use super::{Case, compare_header, joined};

const CUBE: &str = "tests/parity/cube10.stl";

#[test]
fn first_vendor_by_name_supplies_model_id() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let process = profiles.join("BBL/process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let case = Case::new("vendor-order");
    let system = case.root.join("datadir/system");
    fs::create_dir_all(&system).unwrap();
    for (vendor, model_id) in [("A", "C11"), ("Z", "BL-P001")] {
        let directory = system.join(vendor);
        fs::create_dir_all(directory.join("machine")).unwrap();
        let index = serde_json::json!({
            "name": vendor,
            "version": "02.05.00.00",
            "force_update": "0",
            "machine_model_list": [{
                "name": "Bambu Lab X1 Carbon",
                "sub_path": "machine/Bambu Lab X1 Carbon.json",
            }],
            "machine_list": [],
            "process_list": [],
            "filament_list": [],
        });
        fs::write(
            system.join(format!("{vendor}.json")),
            serde_json::to_vec(&index).unwrap(),
        )
        .unwrap();
        let model_path = profiles.join("BBL/machine/Bambu Lab X1 Carbon.json");
        let mut model: serde_json::Value =
            serde_json::from_slice(&fs::read(model_path).unwrap()).unwrap();
        model["model_id"] = serde_json::json!(model_id);
        fs::write(
            directory.join("machine/Bambu Lab X1 Carbon.json"),
            serde_json::to_vec(&model).unwrap(),
        )
        .unwrap();
    }
    for vendor in ["BBL", "OrcaFilamentLibrary"] {
        symlink(profiles.join(vendor), system.join(vendor)).unwrap();
        symlink(
            profiles.join(format!("{vendor}.json")),
            system.join(format!("{vendor}.json")),
        )
        .unwrap();
    }
    let mut complete =
        super::bed_bundle::flatten_machine(&profiles, "Bambu Lab X1 Carbon 0.4 nozzle");
    complete.as_object_mut().unwrap().remove("default_bed_type");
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
        repo_root().join(CUBE).into_os_string(),
    ];
    let (native_cwd, ares_cwd) = case.compare(&argv, true);
    compare_header(
        &gcode(&native_cwd),
        &gcode(&ares_cwd),
        "curr_bed_type",
        &case.root,
    );
}
