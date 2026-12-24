use std::fs;

use super::{
    ares, compare, model_archive, native, repair_route::compare_synthetic_covered,
    write_native_presets,
};
use crate::OrcaRunner;

fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let vertices = vec![
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    (vertices, triangles)
}

type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

fn joined(parts: Vec<Mesh>) -> Mesh {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (part_vertices, part_triangles) in parts {
        let offset = vertices.len();
        vertices.extend(part_vertices);
        triangles.extend(
            part_triangles
                .into_iter()
                .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
        );
    }
    (vertices, triangles)
}

fn tetrahedron(shift: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = shift;
    (
        vec![
            [x - 5.0, y - 5.0, z - 5.0],
            [x + 5.0, y - 5.0, z - 5.0],
            [x - 5.0, y + 5.0, z - 5.0],
            [x - 5.0, y - 5.0, z + 5.0],
        ],
        vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    )
}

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

fn isolated_collinear_facet() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined(vec![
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
    joined(vec![sheet, tetrahedron([20.0, 0.0, 0.0])])
}

fn mesh_3mf((vertices, triangles): (Vec<[f32; 3]>, Vec<[usize; 3]>)) -> Vec<u8> {
    let mut xml = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="Mesh" type="model"><mesh><vertices>"#,
    );
    for [x, y, z] in vertices {
        xml += &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#);
    }
    xml += "</vertices><triangles>";
    for [v1, v2, v3] in triangles {
        xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
    }
    xml += r#"</triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0"/></build></model>"#;
    model_archive(&xml)
}

pub(super) fn compare_mesh(name: &str, mesh: (Vec<[f32; 3]>, Vec<[usize; 3]>)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join(name), mesh_3mf(mesh)).unwrap();
    write_native_presets(root);
    let expected = native(&runner, name, false, true);
    let actual = ares(&runner, name, false, true);
    assert_eq!(expected.len(), 1, "{}", root.display());
    compare(&expected, &actual);
}

#[test]
fn export_stl_repair_closed_zero_area_face_matches_native() {
    compare_mesh("ZeroAreaFace.3mf", closed_zero_area_face());
}

#[test]
fn export_stl_repair_open_top_degenerate_flap_matches_native() {
    compare_mesh("DegenerateFlap.3mf", open_top_degenerate_flap());
}

#[test]
fn export_stl_repair_isolated_collinear_facet_matches_native() {
    compare_mesh("IsolatedCollinear.3mf", isolated_collinear_facet());
}

fn cap_collapse() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    (
        vec![
            [0.0, 0.0, 0.0],
            [-5.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [0.0, 5.0, 0.0],
            [0.0, 2.0, -5.0],
        ],
        vec![[0, 1, 2], [0, 2, 3], [0, 3, 1], [4, 2, 1], [4, 3, 2]],
    )
}

fn strip_collapse() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    (
        vec![
            [-5.0, 0.0, 5.0],
            [-2.0, 0.0, 5.0],
            [2.0, 0.0, 5.0],
            [5.0, 0.0, 5.0],
            [-5.0, 5.0, 5.0],
            [5.0, 5.0, 5.0],
            [-5.0, -5.0, 5.0],
            [5.0, -5.0, 5.0],
            [-5.0, 5.0, -5.0],
            [5.0, 5.0, -5.0],
            [-5.0, -5.0, -5.0],
            [5.0, -5.0, -5.0],
        ],
        vec![
            [0, 3, 2],
            [0, 2, 1],
            [0, 1, 4],
            [1, 5, 4],
            [1, 2, 5],
            [2, 3, 5],
            [0, 6, 7],
            [0, 7, 3],
            [0, 4, 8],
            [0, 8, 10],
            [0, 10, 6],
            [3, 9, 5],
            [3, 11, 9],
            [3, 7, 11],
            [4, 9, 8],
            [4, 5, 9],
            [6, 11, 7],
            [6, 10, 11],
            [10, 8, 9],
        ],
    )
}

#[test]
fn export_stl_repair_cap_collapse_matches_native() {
    compare_mesh("CapCollapse.3mf", cap_collapse());
}

#[test]
fn export_stl_repair_strip_collapse_matches_native() {
    compare_mesh("StripCollapse.3mf", strip_collapse());
}

#[test]
fn export_stl_repair_collinear_loop_centroid_fan_matches_native() {
    compare_mesh("CentroidFan.3mf", collinear_loop_centroid_fan());
}

/// The face of the hole takes the place of the removed border face.
#[test]
fn export_stl_repair_hole_reuses_removed_face_slots_matches_native() {
    let vertices = vec![
        [6.0, 4.0, 0.0],
        [0.0, 0.0, 0.0],
        [4.0, 0.0, 2.0],
        [3.0, 2.0, 0.0],
        [0.0, 4.0, 0.0],
        [4.0, 4.0, 0.0],
    ];
    let triangles = vec![[0, 1, 2], [1, 3, 2], [0, 4, 5], [0, 5, 3], [0, 1, 3]];
    compare_synthetic_covered("ReusedSlot.stl", &vertices, &triangles);
}

/// The center of the fan falls on a vertex of the loop. The edge between them
/// cannot be collapsed, so a star replaces the faces around it.
#[test]
fn export_stl_repair_fan_center_on_loop_vertex_matches_native() {
    let vertices = vec![
        [0.0, 6.0, 6.0],
        [3.0, 3.0, 0.0],
        [12.0, 0.0, 0.0],
        [0.0, 6.0, 0.0],
        [6.0, 0.0, 0.0],
    ];
    let triangles = vec![[0, 1, 2], [1, 3, 2], [3, 0, 2], [1, 0, 4], [0, 3, 4]];
    compare_synthetic_covered("FanCenterStar.stl", &vertices, &triangles);
}

/// A fan center on a vertex of its loop, next to a second hole.
#[test]
fn export_stl_repair_fan_center_next_to_second_hole_matches_native() {
    let vertices = vec![
        [29.0, 58.0, 29.0],
        [0.0, 29.0, 29.0],
        [87.0, 58.0, 0.0],
        [68.0, 65.0, 12.0],
        [0.0, 0.0, 0.0],
        [0.0, 58.0, 58.0],
        [58.0, 0.0, 87.0],
        [87.0, 87.0, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 4, 5],
        [2, 1, 3],
        [1, 4, 3],
        [2, 6, 7],
        [0, 5, 1],
    ];
    compare_synthetic_covered("FanCenterSecondHole.stl", &vertices, &triangles);
}
