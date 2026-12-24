use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c12_exhaust_fan_command_carries_gcode_comment() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c12-exhaust-fan-comment-");
    let presets = preset_files(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["gcode_comments"] = json!("1");
    let process_path = root.join("process-exhaust-comment.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let mut filament: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[2]).unwrap()).unwrap();
    filament["activate_air_filtration"] = json!("1");
    let filament_path = root.join("filament-exhaust.json");
    fs::write(&filament_path, serde_json::to_vec(&filament).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("tests/parity/cube10.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filament_path.to_str().unwrap().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
