use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn s028_empty_layer_emits_layer_end_timelapse() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-s028-empty-timelapse-");
    let presets = preset_files(&root, "BBL", "Bambu Lab A1 mini 0.2 nozzle");
    let model = repo_root().join("OrcaSlicer/resources/profiles/Voron/Voron_250_build_plate.stl");
    let settings = format!("{};{}", presets[0], presets[1]);
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        "--enable-support=1".into(),
        "--support-line-width=120%".into(),
        "--support-style=tree_strong".into(),
        "--tree-support-auto-brim=0".into(),
        "--tree-support-brim-width=0".into(),
        "--scale".into(),
        "0.264".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

#[test]
fn s028_raft_layer_emits_layer_end_timelapse() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-s028-raft-timelapse-");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 V2 0.4 nozzle");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    machine["printer_structure"] = json!("i3");
    machine["time_lapse_gcode"] = json!("M971 S11 C10 O0\n");
    let machine_path = root.join("machine-raft-timelapse.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["raft_layers"] = json!("3");
    process["support_type"] = json!("normal(auto)");
    let process_path = root.join("process-raft-timelapse.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", machine_path.display(), process_path.display());
    let model = repo_root().join("OrcaSlicer/tests/data/overhang.obj");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
