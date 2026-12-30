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
        // 2.5.5 GCodeWriter.cpp:1120 emits four-decimal XYZ for high-precision travel.
        &["G1 Z0.6448 X110.225 Y91.225 E0.126018"],
    );
}
