//! `OrcaSlicer.cpp:4911-4936,5278`:
//! `--assemble --info` on multi-AMF inputs merges all loaded AMF objects into
//! a single assembled object before reporting dimensions (`size_z = 60.000000`).

use std::fs;

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

#[test]
fn assemble_info_multi_amf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-amf-info-")
        .tempdir()
        .unwrap();
    let n = tmp.path().join("native");
    let a = tmp.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();

    let cube = parity_fixture("export-stl-direct/cube.amf");
    let shifted = parity_fixture("export-stl-direct/shifted.amf");
    let args = [
        "--assemble",
        "--info",
        cube.to_str().unwrap(),
        shifted.to_str().unwrap(),
    ];

    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "native failed: {}", native.stderr);
    assert_eq!(ares.code, native.code, "exit mismatch: {}", ares.stderr);
    assert_eq!(ares.stdout, native.stdout, "stdout mismatch");
    assert_eq!(ares.stderr, native.stderr, "stderr mismatch");
    assert!(
        ares.stdout.contains("size_z = 60.000000"),
        "expected merged AMF size_z = 60.000000, got:\n{}",
        ares.stdout
    );
}
