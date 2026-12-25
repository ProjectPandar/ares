use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

/// Smooth spiral vase projects onto the previous layer using `SpiralVaseHelpers::distance`
/// (`SpiralVase.cpp:19`), unclamped float progress (`:156`), and float extrusion scaling
/// (`:187-195`).
#[test]
fn spiral_vase_smooth_matches_native_coordinates_and_extrusion() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-spiral-vase-smooth-");
    let presets = preset_files(&root, "FLSun", "FLSun Super Racer 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in [
        ("brim_object_gap", "0.2"),
        ("spiral_mode", "1"),
        ("spiral_mode_smooth", "1"),
        ("spiral_starting_flow_ratio", "0.5"),
        ("wall_loops", "1"),
        ("top_shell_layers", "0"),
        ("sparse_infill_density", "0%"),
        ("enable_support", "0"),
        ("enforce_support_layers", "0"),
        ("detect_thin_wall", "0"),
        ("overhang_reverse", "0"),
        ("timelapse_type", "0"),
        ("raft_layers", "0"),
    ] {
        process[key] = json!(value);
    }
    let process_path = root.join("process-spiral-smooth.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root()
        .join("OrcaSlicer/tests/data/texture_import/two_color_sphere/test_two_color_sphere.obj");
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
