//! `OrcaSlicer.cpp:5278`, `Orient.cpp:153-203`:
//! `--assemble --orient 1 --export-3mf` emits the same orientation cost table
//! to stdout as Native OrcaSlicer alongside the oriented 3MF archive.

use std::fs;

use super::{
    route_harness::{parity_fixture, preset_paths, run_ares, run_native},
    square_stl,
};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

#[test]
fn assemble_orient_export_3mf_emits_diagnostic_and_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-orient-3mf-")
        .tempdir()
        .unwrap();
    let tall = tmp.path().join("tall.stl");
    fs::write(&tall, square_stl([0.0, 0.0], 4.0, 30.0)).unwrap();

    let (settings, filament) = preset_paths();
    let cube = parity_fixture("cube10.stl");
    let cube_str = cube.to_str().unwrap();
    let tall_str = tall.to_str().unwrap();

    for (label, second) in [("cubes", cube_str), ("tall", tall_str)] {
        let n = tmp.path().join(format!("native-{label}"));
        let a = tmp.path().join(format!("ares-{label}"));
        fs::create_dir_all(&n).unwrap();
        fs::create_dir_all(&a).unwrap();

        let args = [
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--assemble",
            "--orient",
            "1",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            cube_str,
            second,
        ];

        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
        assert_eq!(ares.code, native.code, "{label} exit: {}", ares.stderr);
        assert_eq!(ares.stdout, native.stdout, "{label} stdout mismatch");
        assert!(
            ares.stdout.contains("unprintability") && ares.stdout.contains("best:"),
            "{label}: expected orientation diagnostic table in stdout, got: {:?}",
            ares.stdout
        );
        assert_eq!(ares.stderr, native.stderr, "{label} stderr mismatch");

        let native_members = archive_members(&n.join("out/out.3mf"));
        let ares_members = archive_members(&a.join("out/out.3mf"));
        compare_archive_members(&ares_members, &native_members, tmp.path());
    }
}
