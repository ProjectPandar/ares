//! Parity for first-layer Hilbert `change_layer` retraction suppression
//! (`GCode.cpp:6732-6735, 8466-8470, 10856-10864`, `GCode.hpp:991`).
//! On the layer 0 -> 1 transition `on_first_layer()` is still `true`, so
//! `bottom_surface_pattern = hilbertcurve` suppresses the trailing retract.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn hilbert_bottom_suppresses_first_layer_change_retract() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-hilbert-change-layer-retract-");
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    process["top_surface_pattern"] = json!("hilbertcurve");
    process["bottom_surface_pattern"] = json!("hilbertcurve");
    process["internal_solid_infill_pattern"] = json!("hilbertcurve");
    process["solid_infill_direction"] = json!("30");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    let settings = format!(
        "{};{}",
        fixtures.join("machine.json").display(),
        process_path.display()
    );
    let model = repo_root().join("tests/parity/pragostroj-tree-hole-propagation/feature-plate.stl");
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
