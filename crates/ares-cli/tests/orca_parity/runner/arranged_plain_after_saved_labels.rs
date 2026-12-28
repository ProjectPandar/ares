#![cfg(target_os = "linux")]

//! Every 3MF instance keeps its saved identifier when a plain 3MF follows a saved project
//! (`bbs_3mf.cpp:2498`, `Model.hpp:1437-1442`).

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{TwoCubes, argv, compare_plates, loaded_presets, work_dir},
};

/// Every instance prints the identifier of its own project.
#[test]
fn plain_project_after_a_saved_one_keeps_its_labels() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir("plain-after-saved-labels-");
    let [saved, plain] = ["saved.3mf", "plain.3mf"].map(|name| root.join(name));
    TwoCubes { plain: false }.write(&saved);
    TwoCubes { plain: true }.write(&plain);
    let [settings, filaments] = loaded_presets(&root, &json!({"gcode_label_objects": "1"}));
    let args = [
        "--slice",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    compare_plates(&root, &argv(&args, &[&saved, &plain]), &runner, 0);
}
