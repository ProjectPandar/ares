//! Direct-model `--export-3mf` parity: CLI model metadata, AMF cloning and
//! per-input filament ids with arranged tower positions
//! (`OrcaSlicer.cpp:1925-1980,5855-5940,8070-8081`).

use std::fs;

use super::route_harness::{parity_fixture, preset_paths, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn compare_direct_export(runner: &OrcaRunner, label: &str, fixture: &str, extra: &[&str]) {
    let tmp = tempfile::Builder::new()
        .prefix(&format!("direct-model-3mf-{label}-"))
        .tempdir()
        .unwrap();
    let n = tmp.path().join("native");
    let a = tmp.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    let (settings, filament) = preset_paths();
    let input = parity_fixture(fixture);
    let input = input.to_str().unwrap();
    let mut args = vec![
        "--debug",
        "0",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--export-3mf",
        "out.3mf",
        "--outputdir",
        "out",
    ];
    args.extend_from_slice(extra);
    args.push(input);
    let native = run_native(runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "{label} native: {}", native.stderr);
    assert_eq!(ares.code, native.code, "{label} exit: {}", ares.stderr);
    assert_eq!(ares.stdout, native.stdout, "{label} stdout");
    assert_eq!(ares.stderr, native.stderr, "{label} stderr");
    compare_archive_members(
        &archive_members(&a.join("out/out.3mf")),
        &archive_members(&n.join("out/out.3mf")),
        tmp.path(),
    );
    if n.join("out/result.json").exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(a.join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(n.join("out/result.json")).unwrap()),
            "{label} result.json"
        );
    }
}

#[test]
fn direct_stl_export_3mf_metadata_entries_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_export(
        &runner,
        "stl-metadata",
        "cube10.stl",
        &["--metadata-name", "k", "--metadata-value", "v"],
    );
}

#[test]
fn direct_amf_clone_objects_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_export(
        &runner,
        "amf-clone",
        "export-stl-direct/cube.amf",
        &["--clone-objects", "2"],
    );
}

#[test]
fn direct_models_with_filament_ids_update_tower_and_extruder_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, fixture) in [
        ("amf-filament-id", "export-stl-direct/cube.amf"),
        ("obj-filament-id", "export-stl-direct/cube.obj"),
    ] {
        compare_direct_export(&runner, label, fixture, &["--load-filament-ids", "1"]);
    }
}
