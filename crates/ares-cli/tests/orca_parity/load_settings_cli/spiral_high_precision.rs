use serde_json::json;

use super::spiral_witness::{compare, spiral_process};

#[test]
fn loaded_spiral_high_precision_gcode_matches_native() {
    let mut process = spiral_process();
    process.push(("high_precision_gcode", json!("1")));
    compare(
        "high-precision",
        "tests/parity/seam-paint-spiral/k1-plain.3mf",
        &[("high_precision_gcode", json!("1"))],
        &process,
        &["G1 Z0.8000 X110.225 Y107.8456 E0.031460"],
    );
}
