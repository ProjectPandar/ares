use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;

const BY_OBJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/by-object.3mf"
));
const BY_LAYER: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/by-layer.3mf"
));

#[test]
fn h2c_sequential_grouping_remaps_the_shared_filament_for_both_objects() {
    compare("h2c-auto-flush-by-object-", BY_OBJECT, "by object");
}

#[test]
fn h2c_sequential_grouping_by_layer_control_retains_the_same_assignment() {
    compare("h2c-auto-flush-by-layer-", BY_LAYER, "by layer");
}

fn compare(prefix: &str, project: &[u8], sequence: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, project, prefix);
    for expected in [
        format!("; print_sequence = {sequence}"),
        "; filament_map = 2,2".to_owned(),
        "; filament_nozzle_map = 1,1".to_owned(),
    ] {
        assert!(
            case.native.lines().any(|line| line == expected),
            "{expected}"
        );
    }
    for object in ["cube-1.stl", "cube-2.stl"] {
        assert!(
            case.native
                .contains(&format!("; printing object {object} "))
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}
