#![cfg(target_os = "linux")]
//! PrintApply.cpp:1420-1455, PrintConfig.cpp:11937-11939 and
//! GCode.cpp:4017-4035, PlaceholderParser.cpp:1046-1076,1225-1242 empty
//! integer-vector variant fill and placeholder vector reads.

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
        .prefix("empty-int-vector-variant-fill-")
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

fn compare_empty_vector_parse_error(name: &str, base: &[u8], options: &[&str]) {
    let Some((root, native_code, ares_code)) = invoke_pair(base, options) else {
        return;
    };
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    assert_eq!(native_code, Some(156), "{name}: Native exit; {root:?}");
    assert_eq!(ares_code, native_code, "{name}: Ares exit; {root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{name}: {channel}; {root:?}"
        );
    }
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "{name}: log; {root:?}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "{name}: result.json; {root:?}"
        ),
        (None, None) => {}
        _ => panic!("{name}: result.json presence; {root:?}"),
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{name}: inventory; {root:?}"
    );
}

#[test]
fn empty_additional_cooling_fan_speed_variant_fill_matches_native() {
    compare_success(
        "additional-cooling-fan-speed",
        X1C,
        &["--additional-cooling-fan-speed", ""],
    );
}

#[test]
fn empty_complete_print_exhaust_fan_speed_variant_fill_matches_native() {
    compare_success(
        "complete-print-exhaust-fan-speed",
        X1C,
        &["--complete-print-exhaust-fan-speed", ""],
    );
}

#[test]
fn empty_during_print_exhaust_fan_speed_variant_fill_matches_native() {
    compare_success(
        "during-print-exhaust-fan-speed",
        X1C,
        &["--during-print-exhaust-fan-speed", ""],
    );
}

#[test]
fn empty_nozzle_temperature_initial_layer_variant_fill_matches_native() {
    compare_success(
        "nozzle-temperature-initial-layer",
        X1C,
        &["--nozzle-temperature-initial-layer", ""],
    );
}

#[test]
fn empty_cool_plate_temp_initial_layer_x1c_reports_empty_vector_parse_error_like_native() {
    compare_empty_vector_parse_error(
        "cool-plate-temp-initial-layer-x1c",
        X1C,
        &["--cool-plate-temp-initial-layer", ""],
    );
}

#[test]
fn empty_cool_plate_temp_initial_layer_mk4_reports_empty_vector_parse_error_like_native() {
    compare_empty_vector_parse_error(
        "cool-plate-temp-initial-layer-mk4",
        MK4,
        &["--cool-plate-temp-initial-layer", ""],
    );
}
