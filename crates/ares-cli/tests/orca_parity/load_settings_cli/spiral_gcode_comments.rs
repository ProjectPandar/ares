use serde_json::json;

use super::spiral_witness::{compare, spiral_process};

#[test]
fn loaded_spiral_gcode_comments_match_native() {
    let mut process = spiral_process();
    process.push(("gcode_comments", json!("1")));
    compare(
        "gcode-comments",
        "tests/parity/seam-paint-spiral/k1-plain.3mf",
        &[],
        &process,
        &[
            "G1 Z.2 F720 ; move to next layer (0)",
            "G1 Z.8 F720 ; lift Z",
        ],
    );
}
