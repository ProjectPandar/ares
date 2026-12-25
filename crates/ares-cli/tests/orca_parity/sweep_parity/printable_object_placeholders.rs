use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn input_filename_base_skips_unprintable_leading_object() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("printable-object-placeholders-");
    let repo = repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let settings = format!(
        "{};{}",
        profiles
            .join("FLSun/machine/FLSun SR 0.4 nozzle.json")
            .display(),
        profiles
            .join("FLSun/process/0.20mm Standard @FLSun SR.json")
            .display()
    );
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--arrange".into(),
        "1".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        profiles
            .join("FLSun/filament/Generic PLA @FLSun.json")
            .into_os_string(),
        profiles.join("Peopoly/magnetox_model.stl").into_os_string(),
        repo.join("tests/parity/stl-closed-import-repair/outward-ascii.stl")
            .into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
