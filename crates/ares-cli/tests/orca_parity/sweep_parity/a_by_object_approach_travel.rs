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

fn toolchange_fixture(
    root: &std::path::Path,
    machine_extra: &[(&str, serde_json::Value)],
    process_extra: &[(&str, serde_json::Value)],
) -> Vec<OsString> {
    let mut argv = by_object_fixture(root, machine_extra, process_extra);
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let filaments = format!(
        "{};{}",
        fixture.join("filament_1.json").display(),
        fixture.join("filament_2.json").display()
    );
    let index = argv
        .iter()
        .position(|arg| arg == "--load-filaments")
        .unwrap();
    argv[index + 1] = filaments.into();
    argv
}

#[test]
fn by_object_change_filament_keeps_position_unclear() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-by-object-change-filament-");
    let argv = toolchange_fixture(
        &root,
        &[("change_filament_gcode", json!("M600\n"))],
        &[
            ("outer_wall_filament_id", json!("2")),
            ("enable_prime_tower", json!("0")),
        ],
    );
    compare_slice(&runner, &root, &argv);
}

/// `gcode_comments` tells the travel's Z line from the forced restatement
/// (`GCode.cpp:9378-9381`) and from the contour reset (`GCode.cpp:9396-9401`).
fn compare_cube_toolchange(prefix: &str, print_sequence: &str, change_filament_gcode: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(prefix);
    let mut argv = toolchange_fixture(
        &root,
        &[("change_filament_gcode", json!(change_filament_gcode))],
        &[
            ("print_sequence", json!(print_sequence)),
            ("outer_wall_filament_id", json!("2")),
            ("enable_prime_tower", json!("0")),
            ("gcode_comments", json!("1")),
        ],
    );
    argv.retain(|arg| !arg.to_string_lossy().ends_with(".obj"));
    argv.push(
        repo_root()
            .join("OrcaSlicer/tests/data/20mm_cube.obj")
            .into_os_string(),
    );
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_layer_cube_toolchange_keeps_single_z() {
    compare_cube_toolchange("sweep-by-layer-cube-toolchange-", "by layer", "M600\n");
}

#[test]
fn by_layer_toolchange_moving_z_writes_travel_and_forced_z() {
    compare_cube_toolchange(
        "sweep-by-layer-toolchange-z-",
        "by layer",
        "M600\nG1 Z{toolchange_z+3} F720\n",
    );
}

#[test]
fn by_object_toolchange_moving_z_writes_travel_and_forced_z() {
    compare_cube_toolchange(
        "sweep-by-object-toolchange-z-",
        "by object",
        "M600\nG1 Z{toolchange_z+3} F720\n",
    );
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
