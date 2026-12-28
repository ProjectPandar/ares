use serde_json::json;

use super::spiral_witness::{compare, spiral_process};

#[test]
fn loaded_spiral_last_bottom_layer_keeps_its_slice_whole() {
    let mut process = spiral_process();
    process.push(("high_precision_gcode", json!("1")));
    compare(
        "last-bottom-layer",
        "tests/parity/spiral-vase-witness/extruder_idler.obj",
        &[("high_precision_gcode", json!("1"))],
        &process,
        &["G1 Z0.6427 X132.504 Y110.6744 E0.004345"],
    );
}

#[test]
fn loaded_spiral_bottom_ignores_interface_shells() {
    let mut process = spiral_process();
    process.extend([
        ("skirt_height", json!("0")),
        ("skirt_loops", json!("0")),
        ("print_sequence", json!("by object")),
        ("interface_shells", json!("1")),
        ("bottom_shell_layers", json!("5")),
    ]);
    // The second part of each object stands on the first, inside the vase bottom.
    compare(
        "interface-shells",
        "tests/parity/spiral-vase-witness/stacked-regions.3mf",
        &[],
        &process,
        &[],
    );
}
