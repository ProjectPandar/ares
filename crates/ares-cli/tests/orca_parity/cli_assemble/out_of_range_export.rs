//! `OrcaSlicer.cpp:6426,6510-6515,7340-7405`, `bbs_3mf.cpp:8650-8710`:
//! `--assemble --slice N --export-3mf` with `N > plate_count` exports the
//! assembled 3MF with header-only `Metadata/slice_info.config` and no panic.

use std::fs;

use super::route_harness::{parity_fixture, preset_paths, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[test]
fn assemble_out_of_range_slice_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-oob-slice-3mf-")
        .tempdir()
        .unwrap();
    let n = tmp.path().join("native");
    let a = tmp.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();

    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let cube_str = cube.to_str().unwrap();
    let args = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--assemble",
        "--slice",
        "2",
        "--export-3mf",
        "out.3mf",
        "--outputdir",
        "out",
        cube_str,
        cube_str,
    ];

    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "native failed: {}", native.stderr);
    assert_eq!(
        ares.code, native.code,
        "exit mismatch:\nares stderr: {}\nnative stderr: {}",
        ares.stderr, native.stderr
    );
    assert_eq!(ares.stdout, native.stdout, "stdout mismatch");
    assert_eq!(ares.stderr, native.stderr, "stderr mismatch");
    assert_eq!(
        result_comparison_bytes(&fs::read(a.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(n.join("out/result.json")).unwrap()),
        "result.json mismatch"
    );

    let native_members = archive_members(&n.join("out/out.3mf"));
    let ares_members = archive_members(&a.join("out/out.3mf"));
    compare_archive_members(&ares_members, &native_members, tmp.path());
}
