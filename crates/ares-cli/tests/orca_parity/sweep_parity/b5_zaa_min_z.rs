use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn b5_zaa_min_z_at_layer_height_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = super::temp_root("sweep-b5-zaa-min-z-");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("BBL/machine/Bambu Lab A1 mini 0.2 nozzle.json");
    let process = profiles.join("BBL/process/0.10mm Standard @BBL A1M 0.2 nozzle.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL A1M 0.2 nozzle.json");
    let model = repo_root().join("tests/parity/overhang.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.display().to_string().into(),
        "--zaa-enabled=1".into(),
        "--zaa-min-z=0.1".into(),
        "--xy-contour-compensation=-0.05".into(),
        "--overhang-1-4-speed=30".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    super::compare_slice(&runner, &root, &argv);
}
