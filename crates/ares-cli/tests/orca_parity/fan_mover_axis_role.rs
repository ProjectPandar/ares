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
fn s_value_numeric_prefix_before_comment_matches_native() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/s-comment.3mf"),
        "fan-mover-axis-role-s-comment-",
        "\nM106 S255;fan on\n",
    );
}

#[test]
fn s_value_numeric_prefix_inside_custom_gcode_matches_native() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/s-comment-custom.3mf"),
        "fan-mover-axis-role-s-comment-custom-",
        "\nM106 S255;fan on\n",
    );
}

#[test]
fn p_value_numeric_prefix_before_comment_matches_native() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/p-comment.3mf"),
        "fan-mover-axis-role-p-comment-",
        "\nM106 P2;aux S255\n",
    );
}

#[test]
fn negative_s_fan_speed_is_not_a_fan_command() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/negative-s.3mf"),
        "fan-mover-axis-role-negative-s-",
        "\nM106 S-1\n",
    );
}

#[test]
fn ten_character_type_tag_keeps_previous_role() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/role-length.3mf"),
        "fan-mover-axis-role-role-length-",
        "\n;TYPE:Brim\n",
    );
}

#[test]
fn leading_plus_axis_value_is_not_parsed() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-axis-role/plus-axis.3mf"),
        "fan-mover-axis-role-plus-axis-",
        "\nG1 X+50 Y0\n",
    );
}
