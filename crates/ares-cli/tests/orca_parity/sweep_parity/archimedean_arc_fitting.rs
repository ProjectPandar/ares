//! Parity for scaled-integer `Circle` and `ArcFitter` evaluation
//! (`Circle.cpp:18-198, 280-492, 576-593`, `ArcFitter.cpp:15-101`).
//! Archimedean-chord surfaces at `resolution = 0` (`tolerance = 0.001 mm`) expose
//! mm-domain round-trip drift at boundary arc-acceptance decisions.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn archimedean_chords_arc_fitting_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-archimedean-arc-fitting-");
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    process["top_surface_pattern"] = json!("archimedeanchords");
    process["bottom_surface_pattern"] = json!("archimedeanchords");
    process["internal_solid_infill_pattern"] = json!("archimedeanchords");
    process["solid_infill_direction"] = json!("30");
    process["enable_arc_fitting"] = json!("1");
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
