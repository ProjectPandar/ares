use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn avoid_crossing_symmetric_detour_uses_f32_boundary_distances() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-avoid-crossing-f32-dist-");
    let presets = preset_files(&root, "Prusa", "Prusa CORE One 0.4 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["enable_support"] = json!("1");
    process["support_type"] = json!("normal(auto)");
    process["support_style"] = json!("grid");
    process["support_interface_pattern"] = json!("concentric");
    process["enable_arc_fitting"] = json!("1");
    process["reduce_crossing_wall"] = json!("1");
    process["make_overhang_printable"] = json!("0");
    process["raft_layers"] = json!("0");
    process["ironing_type"] = json!("no ironing");
    process["max_volumetric_extrusion_rate_slope"] = json!("0");
    process["accel_to_decel_enable"] = json!("0");
    process["slowdown_for_curled_perimeters"] = json!("0");
    process["skirt_loops"] = json!("0");
    process["brim_type"] = json!("no_brim");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let model = repo_root().join("OrcaSlicer/resources/handy_models/Voron_Design_Cube_v7.drc");
    let settings = format!("{};{}", presets[0], process_path.display());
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
