//! A loaded project without `filament_colour`: the CLI takes its filament count
//! from the authored `filament_settings_id` list (`OrcaSlicer.cpp:1823`, `:1893`) and
//! grows the palette to it from the one-entry definition default
//! (`OrcaSlicer.cpp:3855-3862`) before both the sliced and unsliced export routes.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::super::export_3mf::{archive_members, compare_archive_members};
use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::saved_build_transforms::prism_stl;
use super::{STL, comparator, invoke, write_inputs};
use crate::OrcaRunner;

const PROJECT: &str = "saved.3mf";
const EXPORT: &str = "export.3mf";
const SETTINGS: &str = "Metadata/project_settings.config";

#[test]
fn colourless_two_filament_sliced_export_matches_native() {
    compare(2, true, true);
}

#[test]
fn colourless_one_filament_sliced_export_matches_native() {
    compare(1, true, true);
}

#[test]
fn colourless_two_filament_unsliced_export_matches_native() {
    compare(2, false, true);
}

#[test]
fn short_palette_rebuilds_the_stored_matrix_on_unsliced_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = saved_project(runner.bin(), &root.join("source/cwd"), 2, true);
    let project = rewrite_project(&source, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["filament_colour"] = json!(["#00FF00"]);
        config.to_string()
    });
    let native = export(runner.bin(), &root.join("native/cwd"), &project, false);
    let ares = export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        &project,
        false,
    );
    compare_archive_members(&archive_members(&native), &archive_members(&ares), &native);
}

#[test]
fn colourless_one_filament_unsliced_export_matches_native() {
    compare(1, false, true);
}

#[test]
fn colour_present_two_filament_sliced_export_matches_native() {
    compare(2, true, false);
}

fn compare(filaments: usize, sliced: bool, remove_colour: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let project = saved_project(
        runner.bin(),
        &root.join("source/cwd"),
        filaments,
        remove_colour,
    );
    let native = export(runner.bin(), &root.join("native/cwd"), &project, sliced);
    let ares = export(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        &project,
        sliced,
    );
    if sliced {
        comparator::compare_members(
            comparator::read_members(&native),
            comparator::read_members(&ares),
        );
    } else {
        compare_archive_members(&archive_members(&native), &archive_members(&ares), &native);
    }
}

fn saved_project(native: &Path, cwd: &Path, filaments: usize, remove_colour: bool) -> Vec<u8> {
    fs::create_dir_all(cwd).unwrap();
    write_inputs(cwd);
    fs::write(cwd.join(STL), prism_stl()).unwrap();
    let process = cwd.join("process.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&process).unwrap()).unwrap();
    config["brim_type"] = json!("no_brim");
    config["enable_prime_tower"] = json!("0");
    fs::write(process, serde_json::to_vec(&config).unwrap()).unwrap();
    let filament_arg = vec!["filament.json"; filaments].join(";");
    let argv = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        &filament_arg,
        "--export-3mf",
        PROJECT,
        STL,
    ];
    assert_eq!(invoke(native, cwd, &argv), Some(0));
    rewrite_project(
        &fs::read(cwd.join(PROJECT)).unwrap(),
        |name, text| match name {
            SETTINGS => {
                let mut config: Value = serde_json::from_str(text).unwrap();
                let settings = config["filament_settings_id"].as_array().unwrap();
                assert_eq!(settings.len(), filaments);
                let diameter = config["filament_diameter"].as_array().unwrap();
                assert_eq!(diameter.len(), filaments);
                if remove_colour {
                    let colours = config.as_object_mut().unwrap().remove("filament_colour");
                    assert_eq!(colours.unwrap().as_array().unwrap().len(), filaments);
                }
                config.to_string()
            }
            _ => text.to_owned(),
        },
    )
}

fn export(bin: &Path, cwd: &Path, project: &[u8], sliced: bool) -> PathBuf {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join(PROJECT), project).unwrap();
    let argv: Vec<&str> = if sliced {
        vec!["--slice", "1", "--export-3mf", EXPORT, PROJECT]
    } else {
        vec!["--export-3mf", EXPORT, PROJECT]
    };
    assert_eq!(invoke(bin, cwd, &argv), Some(0), "export in {cwd:?}");
    cwd.join(EXPORT)
}
