#![cfg(target_os = "linux")]
use std::io::Read;

use ares_core::{ConfigOverrides, GenerationMetadata};
use serde_json::json;
use zip::ZipArchive;

use crate::{
    case_support::invoke_cli,
    runner::{OrcaRunner, native_api_cli::NativeCase, repo_root},
};

const H2C_MANUAL_MULTI_NOZZLE: &str = "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf";
const H2C_MANUAL_TWO_FILAMENTS: &str =
    "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf";
const H2C_INVENTORY_CONTEXTS: &str = "nozzle-id-diameters/h2c-inventory-contexts.3mf";
const H2C_NOZZLE_CARRYOVER: &str = "h2c-nozzle-carryover/nonzero-load-unload.3mf";
const H2C_SINGLE_OBJECT: &str = "h2c-manual-hybrid/mixed-standard.3mf";

#[test]
fn by_object_export_slice_info_uses_published_grouping_result() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let manual_by_layer = ["--print-sequence", "by layer"];
    let manual_by_object = ["--print-sequence", "by object"];
    for (label, fixture) in [
        ("manual-multi-nozzle", H2C_MANUAL_MULTI_NOZZLE),
        ("manual-two-filaments", H2C_MANUAL_TWO_FILAMENTS),
        ("manual-inventory", H2C_INVENTORY_CONTEXTS),
        (
            "manual-inventory-scalars",
            "nozzle-id-diameters/scalars/h2c-inventory-contexts.3mf",
        ),
        ("manual-carryover", H2C_NOZZLE_CARRYOVER),
    ] {
        compare_slice_info(&runner, label, fixture, &manual_by_layer);
        compare_slice_info(&runner, label, fixture, &manual_by_object);
    }
    for options in [&manual_by_layer, &manual_by_object] {
        compare_slice_info_group_error(
            &runner,
            "manual-hybrid",
            "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_hybrid.3mf",
            options,
        );
    }
    compare_slice_info(
        &runner,
        "manual-single-layer",
        H2C_SINGLE_OBJECT,
        &manual_by_layer,
    );
    compare_slice_info(
        &runner,
        "manual-single-object",
        H2C_SINGLE_OBJECT,
        &manual_by_object,
    );
    compare_slice_info(
        &runner,
        "nozzle-manual-multi-object-layer",
        "bbl-type1-tower/h2c-0.8-same-head.3mf",
        &manual_by_layer,
    );
    compare_slice_info(
        &runner,
        "nozzle-manual-multi-object",
        "bbl-type1-tower/h2c-0.8-same-head.3mf",
        &["--print-sequence", "by object", "--arrange", "1"],
    );
    for sequence in ["by layer", "by object"] {
        compare_slice_info(
            &runner,
            "nozzle-manual-single",
            H2C_SINGLE_OBJECT,
            &[
                "--print-sequence",
                sequence,
                "--filament-map-mode",
                "Nozzle Manual",
                "--filament-map",
                "2",
                "--filament-nozzle-map",
                "0",
                "--filament-volume-map",
                "0",
            ],
        );
    }
}

fn compare_slice_info(runner: &OrcaRunner, label: &str, fixture: &str, options: &[&str]) {
    let root = tempfile::Builder::new()
        .prefix(&format!("by-object-slice-info-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = repo_root().join("tests/parity").join(fixture);
    let input = input.to_str().unwrap();
    let args = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
    ]
    .into_iter()
    .chain(options.iter().copied())
    .chain(std::iter::once(input))
    .collect::<Vec<_>>();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (native.as_path(), runner.bin().as_path()),
        (
            ares.as_path(),
            std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        ),
    ] {
        std::fs::create_dir_all(cwd).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(0), "{label} {cwd:?}");
    }
    let native_xml = read_member(&native.join("out/e.3mf"), "Metadata/slice_info.config");
    let ares_xml = read_member(&ares.join("out/e.3mf"), "Metadata/slice_info.config");
    assert_eq!(ares_xml, native_xml, "{label}: Metadata/slice_info.config");
}

fn compare_slice_info_group_error(
    runner: &OrcaRunner,
    label: &str,
    fixture: &str,
    options: &[&str],
) {
    // 2.5.5 ToolOrdering.cpp:1949 rejects this manual hybrid grouping with 156.
    let root = tempfile::Builder::new()
        .prefix(&format!("by-object-slice-info-{label}-group-error-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = repo_root().join("tests/parity").join(fixture);
    let input = input.to_str().unwrap();
    let args = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
    ]
    .into_iter()
    .chain(options.iter().copied())
    .chain(std::iter::once(input))
    .collect::<Vec<_>>();
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", std::path::Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = root.join(side).join("cwd");
        std::fs::create_dir_all(&cwd).unwrap();
        assert_eq!(
            invoke_cli(bin, &cwd, &args),
            Some(156),
            "{label} {side} {cwd:?}"
        );
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            std::fs::read(root.join("ares").join(channel)).unwrap(),
            std::fs::read(root.join("native").join(channel)).unwrap(),
            "{label} {channel}: {root:?}"
        );
    }
}

fn read_member(archive: &std::path::Path, member: &str) -> String {
    let file = std::fs::File::open(archive).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut entry = zip.by_name(member).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn by_object_manual_multi_nozzle_keeps_saved_nozzle_map_in_config() {
    for (label, fixture) in [
        ("multi-nozzle", H2C_MANUAL_MULTI_NOZZLE),
        ("two-filaments", H2C_MANUAL_TWO_FILAMENTS),
        ("inventory-contexts", H2C_INVENTORY_CONTEXTS),
        ("nozzle-carryover", H2C_NOZZLE_CARRYOVER),
    ] {
        compare_by_object(label, fixture, "1");
    }
}

#[test]
fn by_layer_manual_multi_nozzle_still_writes_derived_nozzle_map() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(H2C_MANUAL_MULTI_NOZZLE);
    let case = NativeCase::slice_live(&runner, &project, "by-layer-manual-nozzle-map-");
    assert_line(&case.native, "; filament_nozzle_map = 0,1,0");
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

#[test]
fn by_object_single_object_manual_keeps_per_object_map_writeback() {
    compare_by_object("single-object", H2C_SINGLE_OBJECT, "1");
}

#[test]
fn by_object_manual_custom_gcode_placeholders_match_grouping_and_saved_maps() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(H2C_MANUAL_MULTI_NOZZLE);
    let gcode = "; LC nz={filament_nozzle_map[0]},{filament_nozzle_map[1]},{filament_nozzle_map[2]} cur={current_nozzle_id} first={initial_nozzle_id} nd={nozzle_diameter_at_nozzle_id[0]},{nozzle_diameter_at_nozzle_id[1]}";
    let overrides = ConfigOverrides::from_cli_json(
        &serde_json::to_vec(&json!({
            "print_sequence": "by object",
            "layer_change_gcode": gcode,
        }))
        .unwrap(),
    )
    .unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        &project,
        "by-object-manual-placeholder-maps-",
        &[
            "--print-sequence",
            "by object",
            "--layer-change-gcode",
            gcode,
        ],
        overrides,
    );
    for expected in [
        "; LC nz=1,1,1 cur=0 first=0 nd=0.4,0.4",
        "; LC nz=1,1,1 cur=1 first=0 nd=0.4,0.4",
    ] {
        assert_line(&case.native, expected);
    }
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

fn compare_by_object(label: &str, fixture: &str, expected_nozzle_map: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let project = load(fixture);
    let overrides = ConfigOverrides::from_cli_json(br#"{"print_sequence":"by object"}"#).unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        &project,
        &format!("by-object-manual-map-{label}-"),
        &["--print-sequence", "by object"],
        overrides,
    );
    assert_line(
        &case.native,
        &format!("; filament_nozzle_map = {expected_nozzle_map}"),
    );
    case.compare(GenerationMetadata::deterministic(2026, 12, 27, 1, 0, 0));
}

fn load(fixture: &str) -> Vec<u8> {
    std::fs::read(repo_root().join("tests/parity").join(fixture)).unwrap()
}

fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "missing {expected:?}"
    );
}
