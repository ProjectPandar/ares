#![cfg(target_os = "linux")]
use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::cli_run,
    load_settings_cli::banner_normalized,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn saved_float_arguments_accept_native_prefix() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-float-arguments-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    let argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--rotate-x=0.4,nil",
        project.to_str().unwrap(),
    ]
    .map(OsString::from);
    let native = cli_run(runner.bin(), root.path(), "native", &argv);
    let ares = cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &argv,
    );
    assert_eq!(native.status.code(), Some(0), "native: {:?}", native.stderr);
    assert_eq!(ares.status.code(), Some(0), "ares: {:?}", ares.stderr);
    let native = fs::read(root.path().join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares = fs::read(root.path().join("ares/cwd/out/plate_1.gcode")).unwrap();
    assert!(
        banner_normalized(&ares) == banner_normalized(&native),
        "G-code differs: {:?}",
        root.path()
    );
}
