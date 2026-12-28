//! Parity for `connect_lines_using_hooks` pair-connect boundary & hole collision
//! (`FillAdaptive.cpp:832, 1022-1035, 1145-1152`): `could_connect` must reject anchor
//! segments that cross boundary contours or internal cavity holes.

use serde_json::json;

use super::adaptive_dome_fixture::check_dome_process;

#[test]
fn support_cubic_pair_connect_respects_cavity_hole_boundary_matches_native() {
    check_dome_process(
        "sweep-adaptive-hooks-hole-",
        &[
            ("sparse_infill_pattern", json!("supportcubic")),
            ("sparse_infill_density", json!("60%")),
            ("layer_height", json!("0.2")),
        ],
    );
}

#[test]
fn support_cubic_combined_pair_connect_respects_boundary_matches_native() {
    check_dome_process(
        "sweep-adaptive-hooks-comb1-",
        &[
            ("sparse_infill_pattern", json!("supportcubic")),
            ("sparse_infill_density", json!("30%")),
            ("infill_combination", json!("1")),
        ],
    );
}
