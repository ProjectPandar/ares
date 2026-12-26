//! Parity for `counterbore_hole_bridging = partiallybridge` when `partial_mask` returns empty
//! (`PerimeterGenerator.cpp:2275, 2300-2301`). Both classic and Arachne paths must preserve the
//! original unsupported surface in `last` instead of dropping it before the empty-mask check.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn counterbore_partiallybridge_empty_mask_arachne_matches_native() {
    check_wall_generator("arachne");
}

#[test]
fn counterbore_partiallybridge_empty_mask_classic_matches_native() {
    check_wall_generator("classic");
}

fn check_wall_generator(wall_generator: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("sweep-cbore-partial-{wall_generator}-"));
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    process["counterbore_hole_bridging"] = json!("partiallybridge");
    process["wall_generator"] = json!(wall_generator);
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
