use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn raft_approach_travel_uses_internal_boundary_after_raft() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-raft-approach-travel-");
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("machine.json")).unwrap()).unwrap();
    machine["fan_speedup_time"] = json!("2");
    machine["fan_kickstart"] = json!("0.3");
    let machine_path = root.join("machine-raft-approach.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["raft_layers"] = json!("2");
    process["reduce_crossing_wall"] = json!("1");
    process["wall_generator"] = json!("arachne");
    let process_path = root.join("process-raft-approach.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", machine_path.display(), process_path.display());
    let model = repo_root().join("OrcaSlicer/tests/data/two_hollow_squares.obj");
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

#[test]
fn raft_external_boundary_ignores_raft_polygon_holes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-raft-hollow-arrange-");
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["raft_layers"] = json!("2");
    process["reduce_crossing_wall"] = json!("1");
    process["wall_generator"] = json!("arachne");
    let process_path = root.join("process-raft-hollow.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!(
        "{};{}",
        fixture.join("machine.json").display(),
        process_path.display()
    );
    let model = repo_root().join("OrcaSlicer/tests/data/two_hollow_squares.obj");
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}

#[test]
fn two_filaments_without_tower_keep_object_copy() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-two-filaments-no-tower-");
    let presets =
        crate::load_settings_cli::preset_files(&root, "Creality", "Creality Ender-3 V2 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["reduce_crossing_wall"] = json!("1");
    process["outer_wall_filament_id"] = json!("2");
    process["enable_prime_tower"] = json!("0");
    let process_path = root.join("process-two-filaments.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let filaments = format!("{};{}", presets[2], presets[2]);
    let model = repo_root().join("OrcaSlicer/tests/data/two_hollow_squares.obj");
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filaments.into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
