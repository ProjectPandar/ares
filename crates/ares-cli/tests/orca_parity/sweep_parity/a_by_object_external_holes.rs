use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

fn run_case(root: &std::path::Path, detour: Option<&str>) -> Vec<OsString> {
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("machine.json")).unwrap()).unwrap();
    machine["extruder_clearance_radius"] = json!("5");
    machine["extruder_clearance_height_to_rod"] = json!("200");
    machine["extruder_clearance_height_to_lid"] = json!("200");
    let machine_path = root.join("machine-holes.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["reduce_crossing_wall"] = json!("1");
    process["print_sequence"] = json!("by object");
    if let Some(detour) = detour {
        process["max_travel_detour_distance"] = json!(detour);
    }
    let process_path = root.join("process-holes.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let data = repo_root().join("OrcaSlicer/tests/data");
    let model = data.join("cube_with_concave_hole.obj");
    [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine_path.display(), process_path.display()).into(),
        "--load-filaments".into(),
        fixture.join("filament.json").display().to_string().into(),
        model.clone().into_os_string(),
        model.into_os_string(),
    ]
    .map(OsString::from)
    .to_vec()
}

#[test]
fn by_object_external_boundary_includes_other_object_holes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-holes-");
    let argv = run_case(&root, None);
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_object_external_boundary_holes_respect_detour_cap() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-holes-cap-");
    let argv = run_case(&root, Some("5"));
    compare_slice(&runner, &root, &argv);
}
