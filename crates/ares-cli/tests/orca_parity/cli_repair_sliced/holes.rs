use super::{box_mesh, compare_resaved};

/// Cube at +/-5 with the top face (z = 5) removed: one horizontal
/// planar boundary cycle.
fn open_top_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    (vertices, triangles)
}

/// Cube with the y = -5 side face removed: one vertical planar
/// boundary cycle that layer planes cross.
fn open_side_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.retain(|face| *face != [0, 1, 5] && *face != [0, 5, 4]);
    (vertices, triangles)
}

#[test]
fn cli_repair_planar_top_hole_saved_volume_matches_native() {
    compare_resaved("open-top.3mf", open_top_cube());
}

#[test]
fn cli_repair_planar_side_hole_saved_volume_matches_native() {
    compare_resaved("open-side.3mf", open_side_cube());
}
