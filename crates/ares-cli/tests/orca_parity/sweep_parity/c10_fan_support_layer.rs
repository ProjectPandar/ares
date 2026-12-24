use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c10_fan_command_stays_in_support_only_layer_stream() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c10-fan-support-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Centauri Carbon 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["enable_support"] = json!("1");
    process["reduce_crossing_wall"] = json!("0");
    let process_path = root.join("process-fan-support.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("OrcaSlicer/resources/profiles/Voron/Voron_250_build_plate.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        "--scale".into(),
        "0.264".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
