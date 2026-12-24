use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn by_layer_brim_precedes_external_planner_arm() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-layer-brim-");
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("machine.json")).unwrap()).unwrap();
    machine["extruder_clearance_radius"] = json!("5");
    machine["extruder_clearance_height_to_rod"] = json!("200");
    machine["extruder_clearance_height_to_lid"] = json!("200");
    let machine_path = root.join("machine-by-layer-brim.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["reduce_crossing_wall"] = json!("1");
    process["print_sequence"] = json!("by layer");
    process["brim_type"] = json!("outer_only");
    process["brim_width"] = json!("4");
    let process_path = root.join("process-by-layer-brim.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", machine_path.display(), process_path.display());
    let data = repo_root().join("OrcaSlicer/tests/data");
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        data.join("two_hollow_squares.obj").into_os_string(),
        data.join("cube_with_concave_hole.obj").into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
