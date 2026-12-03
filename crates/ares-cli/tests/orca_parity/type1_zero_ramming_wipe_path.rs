use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, has_rows: bool, same_head_precool: Option<bool>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    let (_, start) = case
        .native
        .split_once("; NOZZLE_CHANGE_START OF0 NF1 ")
        .unwrap();
    let (ramming, end) = start.split_once("; NOZZLE_CHANGE_END OF0 NF1 ").unwrap();
    assert_eq!(
        ramming.lines().any(|line| {
            line.starts_with("G1 ") && line.split_whitespace().any(|word| word.starts_with('E'))
        }),
        has_rows
    );
    if let Some(precool) = same_head_precool {
        let preamble = if precool {
            "M632 S1 M N\nM400\nM104 T0 S180 N0\nM106 S255\nM633\n"
        } else {
            "M632 S1 M N\nM633\n"
        };
        let (_, body) = ramming.split_once('\n').unwrap();
        assert!(body.starts_with(preamble));
    }
    if !has_rows {
        let (retraction, _) = end.split_once("; filament end gcode").unwrap();
        assert_eq!(
            retraction.lines().find(|line| line.starts_with("G1 ")),
            Some("G1 E-2")
        );
        assert!(!retraction.contains("; WIPE_START"));
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn same_head_stock_length_keeps_ramming() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf"),
        "type1-zero-row-h2c-0.8-same-head-",
        true,
        Some(true),
    );
}

#[test]
fn same_head_short_length_keeps_ramming() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-ramming-wipe-path/same-head-short.3mf"),
        "type1-zero-row-same-head-short-",
        true,
        Some(true),
    );
}

#[test]
fn same_head_stock_length_without_precooling_keeps_ramming() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-zero-ramming-wipe-path/same-head-stock-no-precool.3mf"
        ),
        "type1-zero-row-same-head-stock-no-precool-",
        true,
        Some(false),
    );
}

#[test]
fn same_head_zero_length_keeps_precool_but_drops_wipe() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-ramming-wipe-path/same-head-zero.3mf"),
        "type1-zero-row-same-head-zero-",
        false,
        Some(true),
    );
}

#[test]
fn same_head_zero_length_without_precooling_drops_wipe() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-zero-ramming-wipe-path/same-head-zero-no-precool.3mf"
        ),
        "type1-zero-row-same-head-zero-no-precool-",
        false,
        Some(false),
    );
}

#[test]
fn h2c_cross_head_stock_length_keeps_ramming() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2c-control.3mf"),
        "type1-zero-row-h2c-control-",
        true,
        None,
    );
}

#[test]
fn h2c_cross_head_zero_length_drops_wipe() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-ramming-wipe-path/h2c-zero.3mf"),
        "type1-zero-row-h2c-zero-",
        false,
        None,
    );
}

#[test]
fn h2d_cross_head_stock_length_keeps_ramming() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2d-control.3mf"),
        "type1-zero-row-h2d-control-",
        true,
        None,
    );
}

#[test]
fn h2d_cross_head_zero_length_drops_wipe() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-ramming-wipe-path/h2d-zero.3mf"),
        "type1-zero-row-h2d-zero-",
        false,
        None,
    );
}
