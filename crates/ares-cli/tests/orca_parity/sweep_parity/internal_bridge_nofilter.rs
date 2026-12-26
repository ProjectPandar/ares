//! Parity for `dont_filter_internal_bridges = nofilter` candidate gathering and ordering
//! (`PrintObject.cpp:3134-3182, 3657-3661, 3764-3773, 3996`).
//! Exercises both `crosshatch` and `grid` sparse infill patterns on `extruder_idler.obj`.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn internal_bridge_nofilter_crosshatch_matches_native() {
    check_pattern("crosshatch");
}

#[test]
fn internal_bridge_nofilter_grid_matches_native() {
    check_pattern("grid");
}

fn check_pattern(pattern: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-internal-bridge-nofilter-{pattern}-"));
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    process["dont_filter_internal_bridges"] = json!("nofilter");
    process["sparse_infill_pattern"] = json!(pattern);
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    let settings = format!(
        "{};{}",
        fixtures.join("machine.json").display(),
        process_path.display()
    );
    let model = repo_root().join("tests/parity/spiral-vase-narrow-layers/extruder_idler.obj");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        fixtures.join("filament.json").into_os_string(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
