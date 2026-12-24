#![cfg(target_os = "linux")]

//! CLI arrangement with two loaded filament presets and no
//! `--load-filament-ids` (spec: docs/architecture/stl-loaded-filament-ids-tower.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

const FIXTURE: &str = "tests/parity/two-loaded-filament-arrange";

fn run_case(name: &str, arrange: bool, models: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(name)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Prusa/machine/Prusa MK4S 0.4 nozzle.json");
    let filament = profiles.join("Prusa/filament/Generic PLA @Prusa MK4S.json");
    let settings = format!(
        "{};{}",
        machine.display(),
        repo.join(FIXTURE).join("process.json").display()
    );
    let mut argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(format!("{};{}", filament.display(), filament.display())),
    ];
    if arrange {
        argv.extend([OsString::from("--arrange"), OsString::from("1")]);
    }
    for model in models {
        argv.push(repo.join(FIXTURE).join(model).into_os_string());
    }
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn two_loaded_filaments_single_obj_arranges_like_native() {
    run_case("two-loaded-single-obj-", true, &["pyramid.obj"]);
}

#[test]
fn two_loaded_filaments_two_models_arrange_like_native() {
    run_case(
        "two-loaded-two-models-",
        false,
        &["repeat-chain.stl", "cube10.stl"],
    );
}

#[test]
fn two_loaded_filaments_plain_3mf_per_object_extruder_arranges_like_native() {
    run_case("two-loaded-plain-3mf-", true, &["plain-extruder2.3mf"]);
}
