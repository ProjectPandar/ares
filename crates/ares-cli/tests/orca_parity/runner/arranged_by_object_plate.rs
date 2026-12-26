#![cfg(target_os = "linux")]

//! CLI global arrangement arranges every unlocked plate regardless of its `print_sequence`
//! (`OrcaSlicer.cpp:5688-5718`).

use std::fs;

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{CUBE, TwoCubes, argv, compare_plates, loaded_presets, work_dir},
    profile_entry::plater_archive::rewrite_archive,
};

/// Printing by object is refused with 193 because the arranged cubes are too close.
const COLLISION: i32 = 193;

/// The STL joins the saved plate that prints by object.
#[test]
fn stl_is_arranged_onto_a_plate_printed_by_object() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir("by-object-stl-");
    let saved = root.join("saved.3mf");
    TwoCubes { plain: false }.write(&saved);
    let archive = rewrite_archive(&fs::read(&saved).unwrap(), |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            text.replacen(
                "  <plate>\n",
                "  <plate>\n    <metadata key=\"print_sequence\" value=\"by object\"/>\n",
                1,
            )
        })
    });
    fs::write(&saved, archive).unwrap();
    let process = json!({"enable_prime_tower": "0", "enable_support": "0"});
    let [settings, filaments] = loaded_presets(&root, &process);
    let args = [
        "--slice",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    let cube = super::repo_root().join(CUBE);
    compare_plates(&root, &argv(&args, &[&saved, &cube]), &runner, COLLISION);
}
