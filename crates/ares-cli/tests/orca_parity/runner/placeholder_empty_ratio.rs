//! `PlaceholderParser.cpp:1170-1325,1829-1840,2333,2497` and `Flow.cpp:27-116`:
//! `empty(vector)`, `FloatOrPercent` `ratio_over` resolution, and line-width defaults.

use super::placeholder_assignment_checks::assert_output_matches_native;
use super::placeholder_deferred_misuse::assert_rejection_matches_native;

const PARAMETER: &str = "parameter of empty() is not a vector variable";
const UNRESOLVED: &str =
    "FloatOrPercent variable failed to resolve the \"ratio_over\" dependencies";

#[test]
fn empty_accepts_empty_and_nonempty_vectors() {
    assert_output_matches_native(
        "empty-ratio/empty-vectors",
        "{local e = repeat(0, 1)}; E={empty(e)} N={empty(nozzle_diameter)}",
    );
}

#[test]
fn empty_rejects_a_scalar_argument() {
    assert_rejection_matches_native(
        "empty-ratio/empty-scalar",
        "; X={empty(layer_height)}",
        PARAMETER,
    );
}

#[test]
fn empty_rejects_an_indexed_vector_argument() {
    assert_rejection_matches_native(
        "empty-ratio/empty-indexed",
        "; X={empty(nozzle_diameter[0])}",
        PARAMETER,
    );
}

#[test]
fn empty_in_an_inactive_ternary_branch_is_skipped() {
    assert_output_matches_native(
        "empty-ratio/empty-inactive",
        "; A={true ? 1 : empty(layer_height)} B={false ? empty(nozzle_diameter[0]) : 2}",
    );
}

#[test]
fn line_width_defaults_and_ratio_over_chains_match_native() {
    assert_output_matches_native(
        "empty-ratio/widths",
        "; B={bridge_line_width} O={outer_wall_line_width} OI={outer_wall_line_width[0]} \
         S={support_line_width} T={top_surface_line_width} A={infill_anchor}",
    );
}

#[test]
fn percent_vectors_resolve_over_parent_vectors() {
    assert_output_matches_native(
        "empty-ratio/vector-percent",
        "; P={small_perimeter_speed} Q={initial_layer_travel_speed} \
         QI={initial_layer_travel_speed[0]} A={bridge_acceleration}",
    );
}

#[test]
fn scalar_percent_over_a_vector_parent_fails_to_resolve() {
    assert_rejection_matches_native(
        "empty-ratio/scalar-vector-parent",
        "; X={wipe_speed}",
        UNRESOLVED,
    );
}
