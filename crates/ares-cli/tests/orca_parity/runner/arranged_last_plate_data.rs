#![cfg(target_os = "linux")]

//! Every loaded 3MF replaces the plate data of the one before (`OrcaSlicer.cpp:1757-1768`), so a
//! last 3MF without plates leaves none.

use std::fs;

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{TwoCubes, argv, loaded_presets, work_dir},
    profile_entry::plater_archive::rewrite_archive,
    sweep_cli_support::compare_cli,
};

fn two_cubes(plain: bool) -> TwoCubes<'static> {
    TwoCubes {
        source: "non-bbl.3mf",
        plain,
        one_filament: false,
        settings: json!({}),
        two_plates: false,
    }
}

fn saved_then_without_plates(name: &str, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let [saved, plain] = ["saved.3mf", "plain.3mf"].map(|name| root.join(name));
    two_cubes(false).write(&saved);
    two_cubes(true).write(&plain);
    let without_plates = rewrite_archive(&fs::read(&plain).unwrap(), |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            let start = text.find("  <plate>").unwrap();
            let end = text.rfind("  </plate>\n").unwrap() + "  </plate>\n".len();
            [&text[..start], &text[end..]].concat()
        })
    });
    fs::write(&plain, without_plates).unwrap();
    let [settings, filaments] = loaded_presets(&root, &json!({}));
    let args = [
        args,
        &["--load-settings", &settings, "--load-filaments", &filaments],
    ]
    .concat();
    compare_cli(&root, &argv(&args, &[&saved, &plain]), &runner);
}

#[test]
fn arrange_after_a_saved_project_uses_the_last_plate_data() {
    saved_then_without_plates("last-plates-", &["--slice", "0", "--arrange", "1"]);
}

#[test]
fn default_arrange_after_a_saved_project_uses_the_last_plate_data() {
    saved_then_without_plates("last-plates-default-", &["--slice", "0"]);
}

/// Every instance prints the identifier of its own project.
#[test]
fn plain_project_after_a_saved_one_keeps_its_labels() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir("last-plates-labels-");
    let [saved, plain] = ["saved.3mf", "plain.3mf"].map(|name| root.join(name));
    two_cubes(false).write(&saved);
    two_cubes(true).write(&plain);
    let [settings, filaments] = loaded_presets(&root, &json!({"gcode_label_objects": "1"}));
    let args = [
        "--slice",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    compare_cli(&root, &argv(&args, &[&saved, &plain]), &runner);
}
