//! `GCode.cpp:7500-7574` + `:6656-6670,5196-5198`: a layer that emits
//! non-empty toolchange g-code (including wipe-tower changes) is not a spiral
//! layer. Inputs are rewritten in memory and re-exported by Native
//! (`--export-3mf`) before slicing.

use std::fs;

use serde_json::{Value, json};

use super::{compare_refusal, compare_slice, spiral_project_resave::native_resave, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn run_case(label: &str, relative: &str, edits: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-toolchange-layer-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let saved = native_resave(&runner, &root, &source, edits);
    let input = root.join("input.3mf");
    fs::write(&input, saved).unwrap();
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

fn run_refusal_case(label: &str, relative: &str, edits: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-toolchange-layer-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let saved = native_resave(&runner, &root, &source, edits);
    let input = root.join("input.3mf");
    fs::write(&input, saved).unwrap();
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    // 2.5.5 Print.cpp:2458 refuses spiral mode for multi-material objects (205).
    compare_refusal(&runner, &root, &argv, 205);
}

fn spiral_only() -> Vec<(&'static str, Value)> {
    vec![("spiral_mode", json!("1"))]
}

#[test]
fn x1c_custom_layer_toolchange_is_not_spiral_matches_native() {
    run_case(
        "x1c-custom-toolchange",
        "tests/parity/session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf",
        &spiral_only(),
    );
}

#[test]
fn modifier_filament_layer_is_not_spiral_matches_native() {
    run_refusal_case(
        "modifier-filament",
        "tests/parity/modifier-feature-filament/sparse_infill.3mf",
        &spiral_only(),
    );
}

#[test]
fn type2_tower_toolchange_layer_is_not_spiral_matches_native() {
    let mut edits = spiral_only();
    edits.push(("z_hop_types", Value::Array(vec![json!("Spiral Lift"); 15])));
    run_case(
        "type2-tower-entry",
        "tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf",
        &edits,
    );
}

#[test]
fn type2_tower_away_layer_is_not_spiral_matches_native() {
    run_case(
        "xplorer-away",
        "tests/parity/timelapse-type2-tower-keepout/xplorer-away.3mf",
        &spiral_only(),
    );
}

#[test]
fn type1_cross_head_toolchange_layer_is_not_spiral_matches_native() {
    run_case(
        "h2d-changed",
        "tests/parity/type1-cross-head-ramming-rate/h2d-changed.3mf",
        &spiral_only(),
    );
}
