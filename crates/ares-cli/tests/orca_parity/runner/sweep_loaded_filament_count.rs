#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:1893,2528-2529,3202-3205,3850-3866`: a project from another program does not
//! set the filament count, so the loaded filaments size every per-filament list.

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

fn compare(prefix: &str, inputs: &[&str], filaments: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles/Creality");
    let filament = profiles.join("filament/CR-PLA @CR-10-all.json");
    let mut argv: Vec<OsString> = ["--outputdir", "out", "--slice", "0", "--load-settings"]
        .map(OsString::from)
        .to_vec();
    argv.extend([
        format!(
            "{};{}",
            profiles
                .join("machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            profiles
                .join("process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        )
        .into(),
        "--load-filaments".into(),
        vec![filament.display().to_string(); filaments]
            .join(";")
            .into(),
    ]);
    argv.extend(
        inputs
            .iter()
            .map(|input| repo.join("tests/parity").join(input).into_os_string()),
    );
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn one_loaded_filament_on_a_two_filament_project_matches_native() {
    compare(
        "sweep-loaded-count-one-",
        &["plain-plate-membership/plain-two-plates.3mf"],
        1,
    );
}

#[test]
fn second_loaded_filament_of_a_one_filament_project_matches_native() {
    compare(
        "sweep-loaded-count-two-",
        &[
            "loaded-filament-count/one-filament-project.3mf",
            "plain-plate-membership/plain-two-plates.3mf",
        ],
        2,
    );
}
