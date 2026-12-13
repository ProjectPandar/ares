use super::repeated_corner_closed::compare_in;

#[test]
fn export_stl_removes_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in("stl-closed-import-repair", "excluded-open");
}

#[test]
fn export_stl_removes_collinear_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in("stl-closed-import-repair", "excluded-degenerate");
}

#[test]
fn export_stl_removes_third_copy_of_isolated_facet_leaving_closed_shell_matches_native() {
    compare_in("stl-closed-import-repair", "excluded-high-valence");
}
