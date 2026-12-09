use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, marker: &str, feed: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    let (_, after_marker) = case.native.split_once(marker).unwrap();
    let (ramming, _) = after_marker.split_once("; NOZZLE_CHANGE_END").unwrap();
    let first_row = ramming
        .lines()
        .find(|line| {
            line.starts_with("G1 ") && line.split_whitespace().any(|word| word.starts_with('E'))
        })
        .unwrap();
    assert_eq!(first_row.split_whitespace().last(), Some(feed));
    case.compare(GenerationMetadata::default());
}

#[test]
fn h2c_falls_back_to_maximum_volumetric_speed() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2c-control.3mf"),
        "type1-h2c-ramming-fallback-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n",
        "F5283",
    );
}

#[test]
fn h2c_uses_outgoing_filament_ramming_rate() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2c-changed.3mf"),
        "type1-h2c-ramming-rate-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n",
        "F352",
    );
}

#[test]
fn h2d_falls_back_to_maximum_volumetric_speed() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2d-control.3mf"),
        "type1-h2d-ramming-fallback-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0\n",
        "F7836",
    );
}

#[test]
fn h2d_uses_outgoing_filament_ramming_rate() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2d-changed.3mf"),
        "type1-h2d-ramming-rate-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0\n",
        "F627",
    );
}
