use super::repeated_corner_closed::compare_in;

#[test]
fn export_stl_retains_open_cube_facets_matches_native() {
    compare_in("tests/parity/cli-info", "cube10-open", false, false);
}

#[test]
fn export_stl_retains_open_remainder_after_degenerate_removal_matches_native() {
    compare_in("tests/parity/cli-info", "cube10-degenerate", false, false);
}

#[test]
fn export_stl_retains_open_overhang_facets_matches_native() {
    compare_in("tests/parity", "overhang", false, false);
}

#[test]
fn export_stl_retains_open_sparse_facets_matches_native() {
    compare_in(
        "tests/profiles/filament-gcode-slots",
        "sparse-runtime",
        false,
        false,
    );
}

#[test]
fn export_stl_retains_overused_bridge_facets_matches_native() {
    compare_in("tests/parity/support-blocker-sliced", "bridge", true, true);
}

#[test]
fn export_stl_retains_open_duplicate_minimal_facets_matches_native() {
    compare_in(
        "tests/parity/arrange-hull",
        "duplicate-minimal",
        false,
        false,
    );
}
