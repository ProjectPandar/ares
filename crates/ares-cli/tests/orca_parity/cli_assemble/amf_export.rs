//! `OrcaSlicer.cpp:1545,4911-4936,7340-7405`:
//! `--assemble --export-3mf` dispatches `.amf` inputs (both multi-AMF and
//! mixed STL+AMF) through the AMF reader instead of falling through to STL.

use std::fs;

use super::route_harness::{parity_fixture, preset_paths, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

#[test]
fn assemble_export_3mf_amf_and_mixed_stl_amf_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("assemble-amf-3mf-")
        .tempdir()
        .unwrap();
    let (settings, filament) = preset_paths();
    let amf1 = parity_fixture("export-stl-direct/cube.amf");
    let amf2 = parity_fixture("export-stl-direct/shifted.amf");
    let stl = parity_fixture("cube10.stl");
    let amf1_str = amf1.to_str().unwrap();
    let amf2_str = amf2.to_str().unwrap();
    let stl_str = stl.to_str().unwrap();

    for (label, first, second) in [
        ("multi-amf", amf1_str, amf2_str),
        ("stl-plus-amf", stl_str, amf2_str),
    ] {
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
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            first,
            second,
        ];

        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
        assert_eq!(ares.code, native.code, "{label} exit: {}", ares.stderr);
        assert_eq!(ares.stdout, native.stdout, "{label} stdout mismatch");
        assert_eq!(ares.stderr, native.stderr, "{label} stderr mismatch");

        let native_members = archive_members(&n.join("out/out.3mf"));
        let ares_members = archive_members(&a.join("out/out.3mf"));
        compare_archive_members(&ares_members, &native_members, tmp.path());
    }
}
