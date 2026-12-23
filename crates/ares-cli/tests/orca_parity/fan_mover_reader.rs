use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8], label: &str, probe: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    assert!(case.native.contains(probe));
    case.compare(GenerationMetadata::default());
}

#[test]
fn homing_move_does_not_update_reader_position() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/g28.3mf"),
        "fan-mover-reader-g28-",
        "\nG28 X0 Y0\n",
    );
}

#[test]
fn lowercase_axis_words_do_not_move_reader() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/lowercase-axis.3mf"),
        "fan-mover-reader-lowercase-axis-",
        "\nG1 x100 y100 f6000\n",
    );
}

#[test]
fn lowercase_command_dispatches_without_reader_update() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/lowercase-command.3mf"),
        "fan-mover-reader-lowercase-command-",
        "\ng1 X100 Y0 F6000\n",
    );
}

#[test]
fn g01_command_keeps_reader_position() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/g01-command.3mf"),
        "fan-mover-reader-g01-command-",
        "\nG01 X100 Y100 F6000\n",
    );
}

#[test]
fn prefix_g1_command_uses_atoi_timing() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/g1foo-command.3mf"),
        "fan-mover-reader-g1foo-command-",
        "\nG1foo X100 Y100 F6000\n",
    );
}

#[test]
fn kickstart_ending_exactly_at_zero_omits_target() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = include_bytes!("../../../../tests/parity/fan-mover-reader/kickstart-zero.3mf");
    let case = NativeCase::slice_live(&runner, project, "fan-mover-reader-kickstart-zero-");
    assert!(case.native.contains("\nM106 S255\n"));
    assert!(!case.native.contains("\nM106 S128\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn decimal_s_fan_speed_casts_to_int16_first() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/s-decimal.3mf"),
        "fan-mover-reader-s-decimal-",
        "\nM106 S76.5\n",
    );
}

#[test]
fn fan_min_pwm_floor_applies_to_kickstart_slowdown_rewrite() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-reader/fan-floor.3mf"),
        "fan-mover-reader-fan-floor-",
        "\n; part_cooling_fan_min_pwm = 30\n",
    );
}
