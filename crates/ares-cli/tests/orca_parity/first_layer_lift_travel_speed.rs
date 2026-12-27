//! `GCodeWriter.cpp:992-1093,1115-1129`: lift-branch first-layer travel speed.

use serde_json::json;

use super::filament_printer_option_fixture::compare_edited;

const SMALL_SEQ: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-default-off.3mf");

#[test]
fn first_layer_lift_and_no_lift_travel_speeds_match_native() {
    for (label, edits) in [
        ("timelapse", vec![("farthest_point_timelapse", json!("1"))]),
        ("z-offset", vec![("z_offset", json!("1"))]),
        (
            "timelapse-faster-initial",
            vec![
                ("farthest_point_timelapse", json!("1")),
                ("initial_layer_travel_speed", json!(["120%"])),
            ],
        ),
        (
            "no-lift-faster-initial",
            vec![
                ("farthest_point_timelapse", json!("1")),
                ("z_hop", json!(["0"])),
                ("initial_layer_travel_speed", json!(["120%"])),
            ],
        ),
        (
            "final-z-faster-initial",
            vec![
                ("farthest_point_timelapse", json!("1")),
                ("z_hop", json!(["0"])),
                ("z_offset", json!("1")),
                ("initial_layer_travel_speed", json!(["120%"])),
            ],
        ),
    ] {
        compare_edited(
            &format!("first-layer-lift-speed-{label}-"),
            SMALL_SEQ,
            edits.as_slice(),
        );
    }
}
