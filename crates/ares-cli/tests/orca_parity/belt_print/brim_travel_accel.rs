//! Belt brim apron null-layer first-layer travel state (`GCode.cpp:6197,10522-10548`,
//! `GCode.hpp:991-1003`).

use serde_json::{Value, json};

use super::{compare_project_with_native, project, rewrite_project};

const TWO_HOLES: &[u8] =
    include_bytes!("../../../../../tests/parity/inner-only-brim/two-holes.3mf");

fn travel_accel_edits(brim_type: &str) -> [(&'static str, Value); 13] {
    [
        ("gcode_flavor", json!("marlin2")),
        ("belt_slice_rotation", json!("x")),
        ("belt_slice_rotation_angle", json!("45")),
        ("brim_type", json!(brim_type)),
        ("brim_width", json!("4")),
        (
            "machine_max_acceleration_extruding",
            json!(["10000", "10000"]),
        ),
        ("machine_max_acceleration_travel", json!(["10000", "10000"])),
        ("default_acceleration", json!("10000")),
        ("initial_layer_acceleration", json!("500")),
        ("travel_acceleration", json!("9000")),
        ("initial_layer_travel_acceleration", json!("6000")),
        ("travel_jerk", json!("9")),
        ("initial_layer_travel_jerk", json!("5")),
    ]
}

fn rewrite_two_holes(brim_type: &str) -> Vec<u8> {
    rewrite_project(TWO_HOLES, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        for (key, value) in [
            ("belt_printer", json!("1")),
            ("gcode_remap_x", json!("rev_x")),
            ("gcode_remap_y", json!("pos_z")),
            ("gcode_remap_z", json!("pos_y")),
            ("enable_arc_fitting", json!("disabled")),
        ] {
            config.insert(key.to_owned(), value);
        }
        for (key, value) in travel_accel_edits(brim_type) {
            config.insert(key.to_owned(), value);
        }
        serde_json::to_vec(&config).unwrap()
    })
}

#[test]
fn belt_brim_outer_only_uses_travel_acceleration_on_apron() {
    let input = project(true, false, &travel_accel_edits("outer_only"), false);
    compare_project_with_native("belt-brim-apron-accel-outer", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == ";TYPE:Brim" || line == "; FEATURE: Brim"),
            "native output must emit belt brim"
        );
        assert!(
            native.lines().any(|line| line == "M204 T9000"),
            "native belt brim apron travel must emit travel_acceleration (M204 T9000)"
        );
    });
}

#[test]
fn belt_brim_outer_and_inner_uses_travel_acceleration_on_apron() {
    let input = rewrite_two_holes("outer_and_inner");
    compare_project_with_native("belt-brim-apron-accel-outer-inner", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == ";TYPE:Brim" || line == "; FEATURE: Brim"),
            "native output must emit outer+inner belt brim"
        );
        assert!(
            native.lines().any(|line| line == "M204 T9000"),
            "native belt brim apron travel must emit travel_acceleration (M204 T9000)"
        );
    });
}

#[test]
fn cartesian_brim_first_layer_uses_initial_layer_travel_acceleration_control() {
    let input = project(false, false, &travel_accel_edits("outer_only"), false);
    compare_project_with_native("cartesian-brim-accel-control", input, |native| {
        assert!(
            native
                .lines()
                .any(|line| line == ";TYPE:Brim" || line == "; FEATURE: Brim"),
            "native output must emit planar brim"
        );
        assert!(
            native.lines().any(|line| line == "M204 T6000"),
            "planar first-layer brim must keep initial_layer_travel_acceleration (M204 T6000)"
        );
    });
}
