//! Tilted belt slicing with negative `print_z` under Auto Lift (`GCode.cpp:10726-10737`,
//! `Print.cpp:876-893`, `PrintObject.cpp:4635-4648`).

use serde_json::json;

use super::{compare, project};

#[test]
fn belt_x_negative_45_with_auto_lift_matches_native() {
    compare(
        "auto-lift-x-neg-45",
        true,
        false,
        &[
            ("belt_slice_rotation", json!("x")),
            ("belt_slice_rotation_angle", json!("-45")),
            ("z_hop_types", json!(["Auto Lift"])),
            ("z_hop", json!(["0.4"])),
        ],
    );
}

#[test]
fn belt_y_45_with_auto_lift_matches_native() {
    compare(
        "auto-lift-y-45",
        true,
        false,
        &[
            ("belt_slice_rotation", json!("y")),
            ("belt_slice_rotation_angle", json!("45")),
            ("z_hop_types", json!(["Auto Lift"])),
            ("z_hop", json!(["0.4"])),
        ],
    );
}

#[test]
fn belt_y_45_decoupled_30_with_auto_lift_matches_native() {
    let input = project(
        true,
        false,
        &[
            ("belt_slice_rotation", json!("y")),
            ("belt_slice_rotation_angle", json!("45")),
            ("belt_frame_tilt_decouple", json!("1")),
            ("belt_frame_tilt_angle", json!("30")),
            ("z_hop_types", json!(["Auto Lift"])),
            ("z_hop", json!(["0.4"])),
        ],
        false,
    );
    super::compare_project("auto-lift-y-45-decoupled-30", input);
}

#[test]
fn belt_x_positive_45_with_auto_lift_control_matches_native() {
    compare(
        "auto-lift-x-pos-45-control",
        true,
        false,
        &[
            ("belt_slice_rotation", json!("x")),
            ("belt_slice_rotation_angle", json!("45")),
            ("z_hop_types", json!(["Auto Lift"])),
            ("z_hop", json!(["0.4"])),
        ],
    );
}
