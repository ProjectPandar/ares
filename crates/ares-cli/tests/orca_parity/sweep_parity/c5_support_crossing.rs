use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c5_support_layers_use_inside_route_with_reduce_crossing_wall() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c5-support-crossing-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Centauri Carbon 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["enable_support"] = json!("1");
    process["support_type"] = json!("normal(auto)");
    process["reduce_crossing_wall"] = json!("1");
    process["fan_speedup_time"] = json!("0");
    let process_path = root.join("process-support-crossing.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("OrcaSlicer/resources/handy_models/OrcaCube_v2.drc");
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
