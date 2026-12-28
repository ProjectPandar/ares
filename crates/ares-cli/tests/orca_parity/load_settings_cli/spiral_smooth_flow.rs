use serde_json::json;

use super::spiral_witness::{compare, spiral_process};

#[test]
fn loaded_spiral_smooth_flow_precision_matches_native() {
    let mut process = spiral_process();
    process.extend([
        ("spiral_mode_smooth", json!("1")),
        ("z_offset", json!("-0.03")),
        ("initial_layer_travel_speed", json!("100%")),
        ("raft_layers", json!("0")),
    ]);
    compare(
        "smooth-flow",
        "tests/parity/spiral-vase-witness/pyramid.obj",
        &[
            ("travel_speed_z", json!(["0"])),
            ("z_offset", json!("-0.03")),
        ],
        &process,
        &["G1 Z10.020 X117.750 Y102.712 E0.49378"],
    );
}

#[test]
fn loaded_spiral_smooth_z_and_blank_lines_match_native() {
    let mut process = spiral_process();
    process.extend([
        ("initial_layer_travel_speed", json!("60")),
        ("z_offset", json!("0.05")),
        ("skirt_loops", json!("0")),
        ("skirt_height", json!("1")),
        ("brim_type", json!("no_brim")),
        ("brim_width", json!("3")),
        ("spiral_mode_smooth", json!("1")),
        ("wall_generator", json!("arachne")),
    ]);
    compare(
        "smooth-layer-z",
        "tests/parity/spiral-vase-witness/extruder_idler.obj",
        &[
            ("travel_speed_z", json!(["7.5"])),
            ("z_hop", json!(["1"])),
            ("z_hop_types", json!(["Slope Lift"])),
            ("z_offset", json!("0.05")),
        ],
        &process,
        &["G1 Z10.276 X113.638 Y112.983 E0.10475"],
    );
}

#[test]
fn loaded_spiral_cleared_final_line_matches_native() {
    let mut process = spiral_process();
    process.extend([
        ("spiral_mode_smooth", json!("1")),
        ("spiral_finishing_flow_ratio", json!("0.5")),
        ("spiral_mode_max_xy_smoothing", json!("10")),
        ("resolution", json!("0.01")),
    ]);
    compare(
        "smooth-cleared-final",
        "tests/parity/spiral-vase-witness/overhang-cap.obj",
        &[],
        &process,
        &["G1 Z1.003 X125.376 Y110.065 E0.02676"],
    );
}
