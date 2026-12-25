#![cfg(target_os = "linux")]

//! The plates take the settings of the last loaded 3MF (`OrcaSlicer.cpp:1757,4701`,
//! `PartPlate.cpp:8548-8553`), and the command line arranges a plate whatever its print sequence is
//! (`OrcaSlicer.cpp:5688-5718`).

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use super::{
    OrcaRunner,
    arranged_project_support::{CUBE, TwoCubes, argv, compare_plates, loaded_presets, work_dir},
    profile_entry::plater_archive::rewrite_archive,
};

/// Printing by object is refused with 193 because the arranged cubes are too close.
const COLLISION: i32 = 193;

fn project(path: &Path, plain: bool, by_object: bool) {
    TwoCubes {
        source: "non-bbl.3mf",
        plain,
        one_filament: false,
        settings: json!({}),
        two_plates: false,
    }
    .write(path);
    if by_object {
        let archive = rewrite_archive(&fs::read(path).unwrap(), |name, text| {
            (name == "Metadata/model_settings.config").then(|| {
                text.replacen(
                    "  <plate>\n",
                    "  <plate>\n    <metadata key=\"print_sequence\" value=\"by object\"/>\n",
                    1,
                )
            })
        });
        fs::write(path, archive).unwrap();
    }
}

fn compare(name: &str, inputs: impl FnOnce(&Path) -> [PathBuf; 2], status: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let [first, second] = inputs(&root);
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
    compare_plates(&root, &argv(&args, &[&first, &second]), &runner, status);
}

fn projects(root: &Path, first_by_object: bool, first_plain: bool) -> [PathBuf; 2] {
    let paths = ["first.3mf", "last.3mf"].map(|name| root.join(name));
    project(&paths[0], first_plain, first_by_object);
    project(&paths[1], true, !first_by_object);
    paths
}

#[test]
fn plate_settings_of_the_last_project_follow_a_saved_one() {
    let inputs = |root: &Path| projects(root, false, false);
    compare("later-plate-saved-", inputs, COLLISION);
}

#[test]
fn plate_settings_of_the_last_project_follow_a_plain_one() {
    let inputs = |root: &Path| projects(root, false, true);
    compare("later-plate-plain-", inputs, COLLISION);
}

/// The last project prints by layer.
#[test]
fn plate_settings_of_the_first_project_are_replaced() {
    let inputs = |root: &Path| projects(root, true, true);
    compare("later-plate-replaced-", inputs, 0);
}

#[test]
fn plate_settings_of_the_last_project_follow_an_stl() {
    let inputs = |root: &Path| {
        let last = root.join("last.3mf");
        project(&last, true, true);
        [super::repo_root().join(CUBE), last]
    };
    compare("later-plate-stl-", inputs, COLLISION);
}

/// The STL joins the saved plate that prints by object.
#[test]
fn stl_is_arranged_onto_a_plate_printed_by_object() {
    let inputs = |root: &Path| {
        let saved = root.join("saved.3mf");
        project(&saved, false, true);
        [saved, super::repo_root().join(CUBE)]
    };
    compare("by-object-stl-", inputs, COLLISION);
}
