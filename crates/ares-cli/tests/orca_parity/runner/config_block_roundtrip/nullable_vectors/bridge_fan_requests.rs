use serde_json::json;

use super::input::settings_variant;
use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/bridge-fan-requests/x1c-two-filaments.3mf"
));

#[test]
fn bridge_fan_requests_retain_across_disabled_control() {
    compare_bridge_request("retained", PROJECT, false);
}

#[test]
fn bridge_fan_requests_no_initial_request() {
    compare_bridge_checkbox("no-request", ["1", "0"], true);
}

#[test]
fn bridge_fan_requests_no_end_marker() {
    compare_bridge_checkbox("no-end", ["0", "1"], false);
}

fn compare_bridge_checkbox(label: &str, enabled: [&str; 2], expect_ironing_fan: bool) {
    let updates = json!({"enable_overhang_bridge_fan": enabled});
    let project = settings_variant(PROJECT, updates.as_object().unwrap());
    compare_bridge_request(label, &project, expect_ironing_fan);
}

fn compare_bridge_request(label: &str, project: &[u8], expect_ironing_fan: bool) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, &format!("bridge-requests-{label}-"));
    let (_, layer) = case.native.split_once("\n; Z_HEIGHT: 2.2\n").unwrap();
    let (layer, _) = layer.split_once("\n; Z_HEIGHT: 2.4\n").unwrap();
    let (_, after_bridge) = layer.split_once("\n; FEATURE: Internal Bridge\n").unwrap();
    let (_, after_change) = after_bridge.split_once("\nT0\n").unwrap();
    let (_, ironing) = after_change.split_once("\n; FEATURE: Ironing\n").unwrap();
    assert_eq!(ironing.contains("\nM106 S76\n"), expect_ironing_fan);
    case.compare(ares_core::GenerationMetadata::default());
}
