use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn single_layer_raft_computes_base_and_interface_heights_for_slim_tree_support() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("single-layer-raft-heights-");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 V2 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["raft_layers"] = json!("1");
    process["raft_contact_distance"] = json!("0.2");
    process["enable_support"] = json!("1");
    process["support_type"] = json!("tree(auto)");
    process["support_style"] = json!("tree_slim");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("tests/parity/normal-support-entry-route/cantilever.stl");
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
