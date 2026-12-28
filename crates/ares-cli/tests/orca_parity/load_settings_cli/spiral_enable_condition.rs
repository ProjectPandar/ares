use serde_json::json;

use super::spiral_witness::{compare, spiral_process};

#[test]
fn loaded_spiral_enable_condition_matches_native() {
    compare(
        "enable-condition",
        "tests/parity/spiral-vase-witness/extruder_idler.obj",
        &[("travel_speed_z", json!(["7.5"]))],
        &spiral_process(),
        &["G1 Z4.603 X135.148 Y106.536 E.01188"],
    );
}

#[test]
fn loaded_spiral_object_bottom_shell_override_matches_native() {
    let mut process = spiral_process();
    process.extend([("skirt_height", json!("0")), ("skirt_loops", json!("0"))]);
    compare(
        "object-bottom-override",
        "tests/parity/spiral-vase-witness/object-bottom-override.3mf",
        &[],
        &process,
        &["G1 Z0.244 X110.225 Y91.225 E0.12059"],
    );
}

#[test]
fn loaded_spiral_counts_perimeters_of_each_region() {
    let mut process = spiral_process();
    process.extend([
        ("skirt_height", json!("0")),
        ("skirt_loops", json!("0")),
        ("print_sequence", json!("by object")),
    ]);
    // Two parts per object: the first object's regions share their walls, the second's do not.
    compare(
        "two-regions",
        "tests/parity/spiral-vase-witness/by-object-two-regions.3mf",
        &[],
        &process,
        &["G1 Z1.700 X193.775 Y108.775 E.59405"],
    );
}

#[test]
fn loaded_spiral_gap_fill_layer_is_not_a_body_layer() {
    let mut process = spiral_process();
    process.extend([("skirt_height", json!("0")), ("skirt_loops", json!("0"))]);
    compare(
        "gap-fill",
        "tests/parity/spiral-vase-witness/gap-fill-bar.3mf",
        &[],
        &process,
        &[";TYPE:Gap infill"],
    );
}

#[test]
fn loaded_spiral_bottom_ends_at_the_first_region_setting() {
    let mut process = spiral_process();
    process.extend([("skirt_height", json!("0")), ("skirt_loops", json!("0"))]);
    // The parts ask for 3 (process) and 5 (part) bottom layers.
    compare(
        "region-bottoms",
        "tests/parity/spiral-vase-witness/two-region-bottom-shells.3mf",
        &[],
        &process,
        &[],
    );
}

#[test]
fn loaded_spiral_irons_the_top_of_the_vase_bottom() {
    let mut process = spiral_process();
    process.push(("ironing_type", json!("top")));
    compare(
        "ironing",
        "tests/parity/spiral-vase-witness/extruder_idler.obj",
        &[],
        &process,
        &[";TYPE:Ironing"],
    );
}
