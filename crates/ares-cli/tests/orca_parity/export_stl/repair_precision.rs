//! Snapped f64 border points stay f64 through self-intersection removal
//! and shell resolution before the final f32 export.

use super::repair_route::compare_covered;

#[test]
fn export_stl_repair_snap_precision_t_junction_a_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/snap_t_junction_box_a.stl");
}

#[test]
fn export_stl_repair_snap_precision_t_junction_b_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/snap_t_junction_box_b.stl");
}

#[test]
fn export_stl_repair_snap_precision_ring_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/snap_jittered_ring.stl");
}
