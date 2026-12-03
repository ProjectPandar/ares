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
fn h2c_keeps_ramming_feed_at_zero_target() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2c-control.3mf"),
        "type1-h2c-control-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n",
        "F5283",
    );
}

#[test]
fn h2c_caps_ramming_feed_at_200_degrees() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-precool-cap/h2c-precool-200.3mf"),
        "type1-h2c-precool-200-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n",
        "F161",
    );
}

#[test]
fn h2c_caps_ramming_feed_at_180_degrees() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-precool-cap/h2c-precool-180.3mf"),
        "type1-h2c-precool-180-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n",
        "F81",
    );
}

#[test]
fn h2d_keeps_ramming_feed_at_zero_target() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2d-control.3mf"),
        "type1-h2d-control-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0\n",
        "F7836",
    );
}

#[test]
fn h2d_caps_ramming_feed_at_200_degrees() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-precool-cap/h2d-precool-200.3mf"),
        "type1-h2d-precool-200-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0\n",
        "F324",
    );
}

#[test]
fn h2d_caps_ramming_feed_at_180_degrees() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-precool-cap/h2d-precool-180.3mf"),
        "type1-h2d-precool-180-",
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0\n",
        "F162",
    );
}
