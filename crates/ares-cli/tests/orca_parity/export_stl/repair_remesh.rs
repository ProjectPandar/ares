//! Local self-intersection remeshing matches Native bytes
//! (`MeshRepair.cpp:850-874`, `PMP::experimental::remove_self_intersections`).
//! real_43ceba5f and real_f5b15a33 are Orca resource plate models
//! (Elegoo Centauri and UltiMaker S5).

use super::repair_route::compare_covered;

#[test]
fn export_stl_repair_remesh_real_43ceba5f_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/real_43ceba5f.stl");
}

#[test]
fn export_stl_repair_remesh_si_spike_through_box_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/si_spike_through_box.stl");
}

#[test]
fn export_stl_repair_remesh_si_side_poke_box_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/si_side_poke_box.stl");
}

#[test]
fn export_stl_repair_remesh_real_f5b15a33_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/real_f5b15a33.stl");
}

#[test]
fn export_stl_repair_remesh_real_767068c7_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/real_767068c7.stl");
}

#[test]
fn export_stl_repair_remesh_seed1027_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/seed1027.stl");
}

#[test]
fn export_stl_repair_remesh_seed2135_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/seed2135.stl");
}

#[test]
fn export_stl_repair_remesh_seed2193_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/seed2193.stl");
}

#[test]
fn export_stl_repair_remesh_two_equal_shells_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/two_equal_shells.stl");
}

/// The wall and the bottom meet in a fold, and the new wall faces would use
/// an edge that only the bottom part of the hole contains.
#[test]
fn export_stl_repair_remesh_folded_box_edge_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/folded_box_edge.stl");
}

/// A vertex almost exactly on a straight box edge. The last bit of the
/// points outside the hole decides which vertex the faces meet in.
#[test]
fn export_stl_repair_remesh_nearly_straight_edge_matches_native() {
    compare_covered("tests/parity/stl-repair-remesh/folded_box_straight_edge.stl");
}
