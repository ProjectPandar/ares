use super::repeated_corner_closed::compare_in;

#[test]
fn export_stl_removes_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in(
        "tests/parity/stl-closed-import-repair",
        "excluded-open",
        true,
        true,
    );
}

#[test]
fn export_stl_removes_collinear_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in(
        "tests/parity/stl-closed-import-repair",
        "excluded-degenerate",
        true,
        true,
    );
}

#[test]
fn export_stl_removes_third_copy_of_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in(
        "tests/parity/stl-closed-import-repair",
        "excluded-high-valence",
        true,
        true,
    );
}
