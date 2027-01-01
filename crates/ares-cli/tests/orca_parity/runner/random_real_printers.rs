//! Reduced W43 random-printer cases: automatic brim thermal lengths and seam spline fitting
//! (MaterialType.cpp:22-100, Geometry/Curves.hpp:115-170, Eigen Householder.h:76-85).

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};
use std::fs;

fn slice(label: &str, project: &[u8]) -> (NativeCase, String) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let native = NativeCase::slice_live_with_args(&runner, project, label, &[]);
    let output = native.root.join("ares");
    fs::create_dir_all(&output).unwrap();
    let command = crate::runner::application::CliCommand::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&output)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(
        command.status.success(),
        "{label}: Ares stderr\n{}",
        String::from_utf8_lossy(&command.stderr)
    );
    let ares = fs::read_to_string(output.join("plate_1.gcode")).unwrap();
    (native, ares)
}

fn matches(label: &str, project: &[u8]) {
    let (native, ares) = slice(label, project);
    assert_eq!(ares, native.native, "{label} G-code");
}

#[test]
fn random_real_printers_brim_thermal_length() {
    matches(
        "brim-thermal-length",
        include_bytes!("../../../../../tests/parity/random-real-printers/brim-thermal-length.3mf"),
    );
}

#[test]
fn random_real_printers_seam_segments() {
    matches(
        "seam-segments",
        include_bytes!("../../../../../tests/parity/random-real-printers/seam-segments.3mf"),
    );
}

#[test]
fn random_real_printers_seam_householder() {
    matches(
        "seam-householder",
        include_bytes!("../../../../../tests/parity/random-real-printers/seam-householder.3mf"),
    );
}
