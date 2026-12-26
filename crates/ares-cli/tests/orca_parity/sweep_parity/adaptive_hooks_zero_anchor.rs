//! Parity for `connect_lines_using_hooks` with `infill_anchor = 0`
//! (`FillAdaptive.cpp:649, 801, 899-925, 1933-1935`): only open `add_hook`
//! is gated on `hook_length < SCALED_EPSILON`; collinear merge, short-line
//! drop/trim, touching midpoint merge, and pair-connections within
//! `infill_anchor_max` still run.

use serde_json::json;

use super::adaptive_dome_fixture::check_dome_process;

#[test]
fn adaptive_cubic_zero_anchor_runs_hook_pipeline_matches_native() {
    check_dome_process(
        "sweep-adaptive-anc0-max0-",
        &[
            ("sparse_infill_pattern", json!("adaptivecubic")),
            ("sparse_infill_density", json!("30%")),
            ("infill_anchor", json!("0")),
            ("infill_anchor_max", json!("0")),
        ],
    );
}

#[test]
fn support_cubic_zero_anchor_max0_runs_hook_pipeline_matches_native() {
    check_dome_process(
        "sweep-support-anc0-max0-",
        &[
            ("sparse_infill_pattern", json!("supportcubic")),
            ("sparse_infill_density", json!("30%")),
            ("infill_anchor", json!("0")),
            ("infill_anchor_max", json!("0")),
        ],
    );
}

#[test]
fn support_cubic_zero_anchor_max12_connects_pairs_matches_native() {
    check_dome_process(
        "sweep-support-anc0-max12-",
        &[
            ("sparse_infill_pattern", json!("supportcubic")),
            ("sparse_infill_density", json!("30%")),
            ("infill_anchor", json!("0")),
            ("infill_anchor_max", json!("12")),
        ],
    );
}
