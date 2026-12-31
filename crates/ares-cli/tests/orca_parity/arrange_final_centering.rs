//! `Arrange.hpp:116-123`, `Model.hpp:1536-1543`, `Geometry.cpp:491-510`:
//! final arrangement centering must reach the exact bed centre.

use std::{fs, process::Command};

use crate::{
    OrcaRunner, golden::compare_ordered_bytes_generator_only, runner::native_api_cli::NativeCase,
};

const SMOOTH_TIMELAPSE: &[u8] = include_bytes!(
    "../../../../tests/parity/spiral-vase-tower-entry/a1-smooth-timelapse-tower.3mf"
);

#[test]
fn arrange_final_centering_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let options = ["--arrange", "1"];
    let case = NativeCase::slice_live_with_args(
        &runner,
        SMOOTH_TIMELAPSE,
        "arrange-final-centering-",
        &options,
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &output.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &output.stderr).unwrap();
    assert!(output.status.success(), "{output:?}; {:?}", case.root);
    compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{error}; {:?}", case.root));
}
