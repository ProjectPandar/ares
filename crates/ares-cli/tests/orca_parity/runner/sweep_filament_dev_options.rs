#![cfg(target_os = "linux")]

//! `PrintConfig.cpp:11430-11443` and `OrcaSlicer.cpp:3815-3834`
//! `filament_dev_*` expansion for fresh CLI STL input
//! (spec: docs/architecture/stl-filament-dev-options.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli_keep_dev};

const FIXTURE: &str = "tests/parity/stl-filament-dev-options";

#[test]
fn stl_filament_dev_options_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-stl-filament-dev-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Voron/machine/Voron 2.4 350 0.4 nozzle.json");
    let process = profiles.join("Voron/process/0.20mm Standard @Voron.json");
    let filament = profiles
        .join("OrcaFilamentLibrary/filament/Generic PLA @System.json")
        .display()
        .to_string();
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(format!("{filament};{filament}")),
        OsString::from("--arrange"),
        OsString::from("0"),
        OsString::from("--support-filament=2"),
        OsString::from("--enable-support=1"),
        OsString::from("--single-extruder-multi-material-priming=1"),
        OsString::from("--support-expansion=1.5"),
        OsString::from("--prime-volume=60"),
        repo.join(FIXTURE).join("hole.stl").into_os_string(),
    ];
    compare_cli_keep_dev(Path::new(&root), &argv, &runner);
}
