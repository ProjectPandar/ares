use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn zero_seam_gap_preserves_zero_length_thick_polyline_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-zero-seam-gap-thick-polyline-");
    let presets = preset_files(&root, "Meltingplot", "Meltingplot CHX 350 0.6 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["seam_gap"] = json!("0");
    process["enable_arc_fitting"] = json!("0");
    process["enable_support"] = json!("0");
    process["sparse_infill_density"] = json!("0%");
    process["skirt_loops"] = json!("0");
    process["brim_type"] = json!("no_brim");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model = repo_root().join("OrcaSlicer/resources/handy_models/Stanford_Bunny.drc");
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
