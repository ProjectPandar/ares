use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8], label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    case.compare(GenerationMetadata::default());
}

#[test]
fn end_insertion_follows_linear_move() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/end-window.3mf"),
        "fan-mover-lead-time-endpoint-end-window-",
    );
}

#[test]
fn end_insertion_follows_rapid_move() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/g0-end-window.3mf"),
        "fan-mover-lead-time-endpoint-g0-end-window-",
    );
}

#[test]
fn start_insertion_precedes_intact_move() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/start-window.3mf"),
        "fan-mover-lead-time-endpoint-start-window-",
    );
}

#[test]
fn interior_insertion_splits_linear_move() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/inside-window.3mf"),
        "fan-mover-lead-time-endpoint-inside-window-",
    );
}

#[test]
fn disabled_timing_preserves_template_order() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/timing-off.3mf"),
        "fan-mover-lead-time-endpoint-timing-off-",
    );
}

#[test]
fn overhang_only_timing_preserves_template_order() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/overhang-only.3mf"),
        "fan-mover-lead-time-endpoint-overhang-only-",
    );
}

#[test]
fn lead_time_with_empty_layer_template() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-lead-time-endpoint/empty-template.3mf"),
        "fan-mover-lead-time-endpoint-empty-template-",
    );
}
