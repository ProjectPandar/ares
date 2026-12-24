use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c3_lockedzag_honors_symmetric_infill_y_axis() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c3-lockedzag-symmetric-");
    let presets = preset_files(&root, "Prusa", "Prusa XL 5T 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["sparse_infill_pattern"] = json!("lockedzag");
    process["symmetric_infill_y_axis"] = json!("1");
    let process_path = root.join("process-lockedzag-symmetric.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("tests/parity/non-symmetric-wedge.stl");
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
