#![cfg(target_os = "linux")]

//! `PerimeterGenerator.cpp:1616-1626` spiral-vase largest outline selection
//! and `GCode/SpiralVase.cpp:185-202` cleared smoothed line
//! (spec: docs/architecture/spiral-vase-narrow-layer-outline.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

const OBJ: &str = "tests/parity/spiral-vase-narrow-layers/extruder_idler.obj";
const PROCESS: &str = "tests/parity/spiral-vase-narrow-layers/process.json";

#[test]
fn spiral_vase_narrow_layers_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-spiral-vase-narrow-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("FLSun/machine/FLSun SR 0.4 nozzle.json");
    let filament = profiles.join("FLSun/filament/Generic PLA @FLSun.json");
    let settings = format!("{};{}", machine.display(), repo.join(PROCESS).display());
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        filament.into_os_string(),
        repo.join(OBJ).into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}
