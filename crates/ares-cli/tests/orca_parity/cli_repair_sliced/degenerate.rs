use super::{box_mesh, compare_resaved, joined_mesh};

fn closed_zero_area_face() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    vertices.push([0.0, -5.0, 5.0]);
    triangles.extend([[8, 4, 5], [8, 5, 6], [8, 6, 7], [8, 7, 4]]);
    (vertices, triangles)
}

fn open_top_degenerate_flap() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    vertices.push([0.0, -5.0, 5.0]);
    triangles.push([4, 5, 8]);
    (vertices, triangles)
}

fn tetrahedron(shift: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = shift;
    let vertices = vec![
        [x - 5.0, y - 5.0, z - 5.0],
        [x + 5.0, y - 5.0, z - 5.0],
        [x - 5.0, y + 5.0, z - 5.0],
        [x - 5.0, y - 5.0, z + 5.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    (vertices, triangles)
}

fn isolated_collinear_facet() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        tetrahedron([0.0; 3]),
        (
            vec![[15.0, 0.0, 0.0], [17.0, 0.0, 0.0], [19.0, 0.0, 0.0]],
            vec![[0, 1, 2]],
        ),
    ])
}

fn collinear_loop_centroid_fan() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let sheet = (
        vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [0.0, 4.0, 0.0],
        ],
        vec![[0, 1, 3], [1, 2, 3]],
    );
    joined_mesh(vec![sheet, tetrahedron([20.0, 0.0, 0.0])])
}

#[test]
fn cli_repair_closed_zero_area_face_saved_volume_matches_native() {
    compare_resaved("zero-area-face.3mf", closed_zero_area_face());
}

#[test]
fn cli_repair_open_top_degenerate_flap_saved_volume_matches_native() {
    compare_resaved("degenerate-flap.3mf", open_top_degenerate_flap());
}

#[test]
fn cli_repair_isolated_collinear_facet_saved_volume_matches_native() {
    compare_resaved("isolated-collinear.3mf", isolated_collinear_facet());
}

#[test]
fn cli_repair_collinear_loop_centroid_fan_saved_volume_matches_native() {
    compare_resaved("centroid-fan.3mf", collinear_loop_centroid_fan());
}
