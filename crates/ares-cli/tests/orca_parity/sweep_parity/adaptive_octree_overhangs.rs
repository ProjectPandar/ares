//! Parity for single-body `adaptivecubic` octree overhang triangles
//! (`PrintObject.cpp:1169-1257`): internal bridge candidates must be triangulated
//! and inserted into the single-body `AdaptiveCubic` octree just as for `SupportCubic`.

use serde_json::json;

use super::adaptive_dome_fixture::check_dome_process;

#[test]
fn adaptive_cubic_single_body_overhangs_lh32_matches_native() {
    check_dome_process(
        "sweep-adaptive-overhang-lh32-",
        &[
            ("sparse_infill_pattern", json!("adaptivecubic")),
            ("sparse_infill_density", json!("45%")),
            ("layer_height", json!("0.32")),
        ],
    );
}

#[test]
fn adaptive_cubic_single_body_overhangs_lh24_matches_native() {
    check_dome_process(
        "sweep-adaptive-overhang-lh24-",
        &[
            ("sparse_infill_pattern", json!("adaptivecubic")),
            ("sparse_infill_density", json!("45%")),
            ("layer_height", json!("0.24")),
        ],
    );
}
