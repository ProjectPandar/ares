use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn bridge_over_infill_uses_unclipped_lower_layer_polygons() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-bridge-unclipped-lower-");
    let presets = preset_files(&root, "Prusa", "Prusa MK4S 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["dont_filter_internal_bridges"] = json!("nofilter");
    process["sparse_infill_density"] = json!("15%");
    process["sparse_infill_pattern"] = json!("crosshatch");
    process["wall_loops"] = json!("2");
    process["top_shell_layers"] = json!("5");
    process["bottom_shell_layers"] = json!("3");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model =
        repo_root().join("tests/parity/bridge-over-infill-unclipped-lower/ringing_tower.drc");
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
