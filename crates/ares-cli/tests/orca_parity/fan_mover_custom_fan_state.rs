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
fn lead_time_keeps_fan_target_after_custom_end() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/lead-legacy.3mf"),
        "fan-mover-custom-fan-state-lead-legacy-",
    );
}

#[test]
fn kickstart_uses_retained_speed_after_legacy_custom_region() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/kick-legacy.3mf"),
        "fan-mover-custom-fan-state-kick-legacy-",
    );
}

#[test]
fn kickstart_uses_retained_speed_after_internal_skip_region() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/kick-internal.3mf"),
        "fan-mover-custom-fan-state-kick-internal-",
    );
}

#[test]
fn disabled_timing_keeps_legacy_custom_sequence() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/off-legacy.3mf"),
        "fan-mover-custom-fan-state-off-legacy-",
    );
}

#[test]
fn ordinary_comments_do_not_start_custom_region() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/kick-plain.3mf"),
        "fan-mover-custom-fan-state-kick-plain-",
    );
}

#[test]
fn custom_auxiliary_command_does_not_affect_part_fan() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/kick-aux.3mf"),
        "fan-mover-custom-fan-state-kick-aux-",
    );
}

#[test]
fn kickstart_with_empty_layer_template() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/kick-empty.3mf"),
        "fan-mover-custom-fan-state-kick-empty-",
    );
}

#[test]
fn lead_time_with_empty_layer_template() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-custom-fan-state/lead-empty.3mf"),
        "fan-mover-custom-fan-state-lead-empty-",
    );
}
