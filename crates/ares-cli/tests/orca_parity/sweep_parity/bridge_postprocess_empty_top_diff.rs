//! Parity for unconditional empty-top difference in bridge postprocessing
//! (`PrintObject.cpp:4007-4012`): `diff(bridging_area, total_top_area)` must still
//! run through Clipper2 when `total_top_area` is empty so degenerate 1-unit micro-loops
//! from `intersection(bridging_area, total_fill_area)` are resolved before subtracting
//! `cut_from_infill` from `stInternalSolid`.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn bridge_postprocess_empty_top_diff_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-bridge-postprocess-empty-top-");
    let presets = preset_files(&root, "Prusa", "Prusa MK4 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["layer_height"] = json!("0.2");
    process["initial_layer_print_height"] = json!("0.2");
    process["wall_loops"] = json!("3");
    process["bottom_shell_layers"] = json!("3");
    process["top_shell_layers"] = json!("4");
    process["line_width"] = json!("110%");
    process["inner_wall_line_width"] = json!("110%");
    process["outer_wall_line_width"] = json!("100%");
    process["internal_solid_infill_line_width"] = json!("120%");
    process["infill_wall_overlap"] = json!("25%");
    process["sparse_infill_density"] = json!("0%");
    process["dont_filter_internal_bridges"] = json!("nofilter");
    let process_path = root.join("process-empty-top-diff.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("OrcaSlicer/resources/handy_models/3DBenchy.drc");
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
