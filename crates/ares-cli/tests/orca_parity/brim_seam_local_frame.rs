//! `GCode.cpp:8589-8632` (`GCode::extrude_loop`): brim loops are split and
//! clipped in local coordinates before `point_to_gcode` applies the writer
//! offset (`GCode.cpp:11702-11705`).

use std::{fs, process::Command};

use crate::{
    OrcaRunner, golden::compare_ordered_bytes_generator_only, runner::native_api_cli::NativeCase,
};

const MULTI_OWNED_GAP: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-owned-gap.3mf");
const MULTI_GAP_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf");

#[test]
fn orient_brim_seam_local_coordinates_match_native() {
    for (label, project) in [
        ("multi-owned-gap", MULTI_OWNED_GAP),
        ("multi-gap-control", MULTI_GAP_CONTROL),
    ] {
        compare(label, project);
    }
}

fn compare(label: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let options = ["--orient", "1"];
    let case = NativeCase::slice_live_with_args(
        &runner,
        project,
        &format!("brim-seam-local-{label}-"),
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
    assert!(
        output.status.success(),
        "{label}: {output:?}; {:?}",
        case.root
    );
    compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}
