use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn s062_zaa_wipe_arc_and_zero_extrusion() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-s062-zaa-wipe-arc-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Neptune 3 Max 1.0 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in [
        ("wipe_before_external_loop", "1"),
        ("alternate_extra_wall", "1"),
        ("skirt_loops", "1"),
        ("skirt_start_angle", "0"),
        ("zaa_enabled", "1"),
        ("zaa_dont_alternate_fill_direction", "1"),
    ] {
        process[key] = json!(value);
    }
    let process_path = root.join("process-zaa-wipe-arc.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("OrcaSlicer/tests/data/frog_legs.obj");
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
