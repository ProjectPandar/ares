use super::unchanged::{compare_3mf, saved_project};

#[test]
fn repair_compacts_cube_vertices_after_flap_removal_in_3mf() {
    if let Some(runner) = saved_project("mesh-edge-pairing/odd-reverse.3mf") {
        compare_3mf(&runner, "odd_reverse");
    }
}

#[test]
fn repair_numbers_retained_then_copied_shell_vertices_in_3mf() {
    if let Some(runner) = saved_project("mesh-edge-pairing/shared-interleaved.3mf") {
        compare_3mf(&runner, "shared_interleaved");
    }
}

#[test]
fn repair_compacts_rejoined_boundary_vertices_after_closed_take_in_3mf() {
    if let Some(runner) = saved_project("stl-closed-import-repair/contradiction-rollback.stl") {
        compare_3mf(&runner, "contradiction_rollback");
    }
}
