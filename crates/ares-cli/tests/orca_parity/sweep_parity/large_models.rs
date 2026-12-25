//! Cases found by the option sweep over models with more than 16000 triangles.

use std::{ffi::OsString, fs};

use serde_json::json;

use super::{compare_slice, temp_root};
use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[path = "large_models/arachne_zero_min_length_factor.rs"]
mod arachne_zero_min_length_factor;
#[path = "large_models/steep_overhang.rs"]
mod steep_overhang;

/// Slices an upstream test model with the printer's stock presets and the
/// given process keys changed, and compares the complete output.
fn compare_changed_process(
    runner: &OrcaRunner,
    label: &str,
    (vendor, printer): (&str, &str),
    changes: &[(&str, &str)],
    model: &str,
) {
    let root = temp_root(&format!("sweep-large-{label}-"));
    let presets = preset_files(&root, vendor, printer);
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    for (key, value) in changes {
        process[*key] = json!(value);
    }
    let process_path = root.join("process-changed.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", presets[0], process_path.display()).into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        repo_root()
            .join("OrcaSlicer/tests/data")
            .join(model)
            .into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(runner, &root, &argv);
}
