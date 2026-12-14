use super::{box_mesh, compare_input, compare_resaved, joined_mesh, materialize, mesh_fixture};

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

/// Two stacked boxes (wide box on a narrow box), centred on the
/// origin in z like the corpus mesh, each missing one bent
/// corner: two triangles are replaced by a diagonal tent pair,
/// leaving one non-planar quadrilateral loop per box. The corner
/// column edge joins the two loop vertices that are not
/// consecutive along the loop.
fn stacked_open_mesh(
    half: f32,
    wide: f32,
    y_half: f32,
    lower_top: f32,
    upper_top: f32,
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (h, w, y) = (half, wide, y_half);
    let base = -upper_top / 2.0;
    let vertices = vec![
        [-h, -y, base],
        [-h, y, base],
        [h, y, base],
        [h, -y, base],
        [-h, -y, base + lower_top],
        [-h, y, base + lower_top],
        [h, -y, base + lower_top],
        [h, y, base + lower_top],
        [-w, -y, base + lower_top],
        [-w, y, base + lower_top],
        [w, y, base + lower_top],
        [w, -y, base + lower_top],
        [-w, -y, base + upper_top],
        [-w, y, base + upper_top],
        [w, -y, base + upper_top],
        [w, y, base + upper_top],
    ];
    let triangles = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 2, 5],
        [4, 6, 2],
        [0, 3, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 2],
        [0, 4, 5],
        [0, 5, 1],
        [3, 2, 7],
        [3, 7, 6],
        [8, 9, 10],
        [8, 10, 11],
        [12, 10, 13],
        [12, 14, 10],
        [8, 11, 14],
        [8, 14, 12],
        [9, 13, 15],
        [9, 15, 10],
        [8, 12, 13],
        [8, 13, 9],
        [11, 10, 15],
        [11, 15, 14],
    ]
    .into_iter()
    .collect();
    (vertices, triangles)
}

#[test]
fn cli_repair_bent_quad_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-stacked.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 10.0, 15.0),
    );
}

#[test]
fn cli_repair_bent_quad_low_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-low.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 5.0, 15.0),
    );
}

#[test]
fn cli_repair_bent_quad_deep_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-deep.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 12.0, 15.0),
    );
}

/// Two disjoint open-top cubes in one mesh: each shell carries its
/// own planar loop.
fn two_open_top_cubes() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let shifted = |dx: f32| {
        let (vertices, triangles) = open_top_cube();
        (
            vertices
                .into_iter()
                .map(|[x, y, z]| [x + dx, y, z])
                .collect(),
            triangles,
        )
    };
    joined_mesh(vec![shifted(-6.0), shifted(6.0)])
}

#[test]
fn cli_repair_planar_two_shells_saved_volume_matches_native() {
    compare_resaved("open-two-shells.3mf", two_open_top_cubes());
}

/// Open pyramid wound inward: apex above a planar square loop,
/// every face written apex-first, so the planar fill closes the
/// shell inward and shell resolution after filling must reverse
/// it (the sparse-runtime corpus predicate; apex-first faces keep
/// the loader's signed volume at zero, matching the corpus file).
fn inward_open_pyramid() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [0.0, 0.0, 5.0],
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4]];
    (vertices, triangles)
}

#[test]
fn cli_repair_filled_inward_pyramid_saved_volume_matches_native() {
    let fixture = materialize("inward-pyramid.3mf", &mesh_fixture(inward_open_pyramid()));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

/// Open-top cube with one front face flipped: orienting flips it
/// back but fan-splitting duplicates the top-loop corners it
/// touches, branching the boundary cycle until duplicated
/// vertices in the cycle are merged.
fn flipped_face_open_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = open_top_cube();
    for face in &mut triangles {
        if *face == [0, 5, 4] {
            *face = [0, 4, 5];
        }
    }
    (vertices, triangles)
}

#[test]
fn cli_repair_flipped_face_open_cube_saved_volume_matches_native() {
    let fixture = materialize(
        "flipped-face-cube.3mf",
        &mesh_fixture(flipped_face_open_cube()),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}
