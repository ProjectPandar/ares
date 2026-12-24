use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn by_object_next_object_origin_travel_is_routed() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-approach-");
    let argv = by_object_fixture(&root, &[], &[]);
    compare_slice(&runner, &root, &argv);
}

fn by_object_fixture(
    root: &std::path::Path,
    machine_extra: &[(&str, serde_json::Value)],
    process_extra: &[(&str, serde_json::Value)],
) -> Vec<OsString> {
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("machine.json")).unwrap()).unwrap();
    machine["extruder_clearance_radius"] = json!("5");
    machine["extruder_clearance_height_to_rod"] = json!("200");
    machine["extruder_clearance_height_to_lid"] = json!("200");
    for (key, value) in machine_extra {
        machine[*key] = value.clone();
    }
    let machine_path = root.join("machine-branch.json");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process["reduce_crossing_wall"] = json!("1");
    process["print_sequence"] = json!("by object");
    for (key, value) in process_extra {
        process[*key] = value.clone();
    }
    let process_path = root.join("process-branch.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", machine_path.display(), process_path.display());
    let data = repo_root().join("OrcaSlicer/tests/data");
    let filament: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture.join("filament.json")).unwrap()).unwrap();
    let path = root.join("filament-0.json");
    fs::write(&path, serde_json::to_vec(&filament).unwrap()).unwrap();
    let load_filaments = path.display().to_string();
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
        settings.into(),
        "--load-filaments".into(),
        load_filaments.into(),
        data.join("overhang.obj").into_os_string(),
        data.join("bridge.obj").into_os_string(),
        data.join("two_hollow_squares.obj").into_os_string(),
    ]
    .map(OsString::from)
    .to_vec()
}

#[test]
fn by_object_max_detour_absolute_refuses_route() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-detour-abs-");
    let argv = by_object_fixture(
        &root,
        &[],
        &[("max_travel_detour_distance", json!("0.001"))],
    );
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_object_max_detour_percent_refuses_route() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-detour-pct-");
    let argv = by_object_fixture(
        &root,
        &[],
        &[("max_travel_detour_distance", json!("0.001%"))],
    );
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_object_time_lapse_keeps_position_unclear() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-timelapse-");
    let argv = by_object_fixture(
        &root,
        &[
            ("printer_structure", json!("i3")),
            ("time_lapse_gcode", json!("M971 S11 C10 O0\n")),
        ],
        &[("timelapse_type", json!("0"))],
    );
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_object_exclusion_volume_origin_travel() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-exclusion-");
    let argv = by_object_fixture(
        &root,
        &[(
            "bed_exclude_volumes",
            json!("0..250;100x0,150x0,150x220,100x220"),
        )],
        &[],
    );
    compare_slice(&runner, &root, &argv);
}
