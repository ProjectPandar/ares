use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn support_bottom_interface_spacing_zero_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("support-bottom-interface-spacing-zero-");
    let presets = preset_files(&root, "BBL", "Bambu Lab A1 mini 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["enable_support"] = json!("1");
    process["support_type"] = json!("tree(auto)");
    process["support_interface_bottom_layers"] = json!("2");
    process["support_bottom_interface_spacing"] = json!("0");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model =
        repo_root().join("OrcaSlicer/tests/data/cube_with_concave_hole_enlarged_standing.obj");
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
