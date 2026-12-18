#![cfg(target_os = "linux")]
//! Config.hpp:1574-1660, 2262-2298 and Config.cpp:1849-1916 empty point and
//! enum vector CLI operands.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const X1C: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const MK4: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("empty-points-enum-vector-operands-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn invoke_pair(base: &[u8], options: &[&str]) -> Option<(PathBuf, Option<i32>, Option<i32>)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = artifact_dir();
    let mut argv = vec!["--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(options);
    argv.push("input.3mf");
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), base).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    Some((root, codes[0], codes[1]))
}

fn compare_success(name: &str, base: &[u8], options: &[&str]) {
    let Some((root, native_code, ares_code)) = invoke_pair(base, options) else {
        return;
    };
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    assert_eq!(native_code, Some(0), "{name}: Native exit; {root:?}");
    assert_eq!(ares_code, native_code, "{name}: Ares exit; {root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{name}: {channel}; {root:?}"
        );
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], 0, "{name}: {root:?}");
    assert_eq!(report["error_string"], "Success.", "{name}: {root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{name}: result.json; {root:?}"
    );
    compare_ordered_bytes_generator_only(
        &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
        &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}; {root:?}"));
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "{name}: log; {root:?}"
    );
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{name}: inventory; {root:?}"
    );
}

#[test]
fn empty_bed_exclude_area_operand_matches_native() {
    compare_success("bed-exclude-area", X1C, &["--bed-exclude-area", ""]);
}

#[test]
fn empty_extruder_offset_operand_matches_native() {
    compare_success("extruder-offset", MK4, &["--extruder-offset", ""]);
}

#[test]
fn empty_head_wrap_detect_zone_operand_matches_native() {
    compare_success(
        "head-wrap-detect-zone",
        MK4,
        &["--head-wrap-detect-zone", ""],
    );
}

#[test]
fn empty_start_end_points_operand_matches_native() {
    compare_success("start-end-points", MK4, &["--start-end-points", ""]);
}

#[test]
fn empty_x1c_extruder_nozzle_volume_type_operand_matches_native() {
    compare_success(
        "x1c-extruder-nozzle-volume-type",
        X1C,
        &["--extruder-nozzle-volume-type", ""],
    );
}

#[test]
fn empty_mk4_extruder_nozzle_volume_type_operand_matches_native() {
    compare_success(
        "mk4-extruder-nozzle-volume-type",
        MK4,
        &["--extruder-nozzle-volume-type", ""],
    );
}

#[test]
fn empty_x1c_overhang_fan_threshold_operand_matches_native() {
    compare_success(
        "x1c-overhang-fan-threshold",
        X1C,
        &["--overhang-fan-threshold", ""],
    );
}

#[test]
fn empty_mk4_overhang_fan_threshold_operand_matches_native() {
    compare_success(
        "mk4-overhang-fan-threshold",
        MK4,
        &["--overhang-fan-threshold", ""],
    );
}
