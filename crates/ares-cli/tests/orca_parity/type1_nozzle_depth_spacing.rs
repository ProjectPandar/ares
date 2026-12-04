use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], prefix: &str, departure_y: &str, ramming: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, prefix);
    let (_, layer) = case.native.split_once("\n; Z_HEIGHT: 0.6\n").unwrap();
    let (layer, _) = layer.split_once("\n; Z_HEIGHT:").unwrap();
    let (_, nozzle) = layer
        .split_once("; NOZZLE_CHANGE_START OF1 NF0 ON1 NN0\n")
        .unwrap();
    let (nozzle, purge) = nozzle
        .split_once("; NOZZLE_CHANGE_END OF1 NF0 ON1 NN0\n")
        .unwrap();
    assert_eq!(
        nozzle.lines().any(|line| {
            line.starts_with("G1 ")
                && line
                    .split_ascii_whitespace()
                    .any(|word| word.starts_with('E'))
        }),
        ramming,
        "outgoing nozzle-change extrusion at Z0.6"
    );
    let (_, after_purge) = purge.split_once("; CP TOOLCHANGE END\n").unwrap();
    let departure = after_purge
        .lines()
        .find(|line| line.starts_with("G1 "))
        .unwrap();
    assert!(
        departure
            .split_ascii_whitespace()
            .eq(["G1", departure_y, "F5400.000000"])
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn rectangle_40mm_consumes_scaled_depth_once() {
    check(
        include_bytes!("../../../../tests/parity/type1-nozzle-depth-spacing/h2c-rectangle-40.3mf"),
        "type1-nozzle-depth-rectangle-40-",
        "Y229.761",
        true,
    );
}

#[test]
fn rectangle_80mm_consumes_scaled_depth_once() {
    check(
        include_bytes!("../../../../tests/parity/type1-nozzle-depth-spacing/h2c-rectangle-80.3mf"),
        "type1-nozzle-depth-rectangle-80-",
        "Y236.108",
        true,
    );
}

#[test]
fn rectangle_10mm_uses_unit_spacing() {
    check(
        include_bytes!("../../../../tests/parity/type1-nozzle-depth-spacing/h2c-rectangle-10.3mf"),
        "type1-nozzle-depth-rectangle-10-",
        "Y225.550",
        true,
    );
}

#[test]
fn rectangle_80mm_accepts_zero_ramming_depth() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-nozzle-depth-spacing/h2c-zero-ramming-80.3mf"
        ),
        "type1-nozzle-depth-zero-ramming-80-",
        "Y236.108",
        false,
    );
}
