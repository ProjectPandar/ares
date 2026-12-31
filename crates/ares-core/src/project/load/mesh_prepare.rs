use crate::project::{
    Point3d, ProjectMesh, indexed_winding,
    model_settings::MeshStatistics,
    model_xml::{Mesh, ModelUnit},
    transform::Transform3d,
};

pub(super) struct PreparedMesh {
    pub(super) mesh: ProjectMesh,
    pub(super) transform: Transform3d,
    pub(super) init_shift: Point3d,
}

pub(super) fn prepare(
    source: &Mesh,
    unit: ModelUnit,
    component_transform: Transform3d,
    repair_statistics: MeshStatistics,
) -> PreparedMesh {
    let factor = unit.millimeter_factor();
    let mut vertices = source
        .vertices
        .vertices
        .iter()
        .map(|vertex| [vertex.x * factor, vertex.y * factor, vertex.z * factor])
        .collect::<Vec<_>>();
    let mut triangles = source
        .triangles
        .triangles
        .iter()
        .map(|triangle| [triangle.v1, triangle.v2, triangle.v3])
        .collect::<Vec<_>>();

    indexed_winding::flip_if_negative(&vertices, &mut triangles, |index| index as usize);
    let pre_center_volume = crate::its_volume::its_volume(&vertices, triangles.iter().copied());

    let shift = center_shift(&vertices);
    let shift_f32 = [shift.x as f32, shift.y as f32, shift.z as f32];
    let raw_vertices = crate::project::domain::center_vertices(&mut vertices, shift_f32);
    let mut mesh = ProjectMesh::new_with_repair_statistics(
        vertices
            .into_iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect(),
        triangles,
        source
            .triangles
            .triangles
            .iter()
            .map(|triangle| triangle.face_property.clone())
            .collect(),
        repair_statistics,
    );
    mesh.stats_volume = Some(pre_center_volume);
    if let Some(raw_vertices) = raw_vertices {
        mesh.set_raw_vertices(raw_vertices);
    }
    mesh.supported_facets = crate::project::facets_annotation::FacetsAnnotation::from_triangles(
        source
            .triangles
            .triangles
            .iter()
            .map(|triangle| &triangle.paint_supports),
    );
    mesh.mmu_segmentation_facets =
        crate::project::facets_annotation::FacetsAnnotation::from_triangles(
            source
                .triangles
                .triangles
                .iter()
                .map(|triangle| &triangle.paint_color),
        );
    mesh.fuzzy_skin_facets = crate::project::facets_annotation::FacetsAnnotation::from_triangles(
        source
            .triangles
            .triangles
            .iter()
            .map(|triangle| &triangle.paint_fuzzy_skin),
    );
    mesh.seam_facets = crate::project::facets_annotation::FacetsAnnotation::from_triangles(
        source
            .triangles
            .triangles
            .iter()
            .map(|triangle| &triangle.paint_seam),
    );
    let has_texture_paint = source.triangles.triangles.iter().any(|triangle| {
        !triangle.paint_texture_0.is_empty()
            || !triangle.paint_texture_1.is_empty()
            || !triangle.paint_texture_2.is_empty()
            || !triangle.paint_texture_3.is_empty()
            || !triangle.paint_texture_4.is_empty()
            || !triangle.paint_texture_5.is_empty()
            || !triangle.paint_texture_6.is_empty()
            || !triangle.paint_texture_7.is_empty()
    });
    if has_texture_paint {
        mesh.texture_displacement_facets = std::array::from_fn(|slot| {
            crate::project::facets_annotation::FacetsAnnotation::from_triangles(
                source
                    .triangles
                    .triangles
                    .iter()
                    .map(|triangle| match slot {
                        0 => &triangle.paint_texture_0,
                        1 => &triangle.paint_texture_1,
                        2 => &triangle.paint_texture_2,
                        3 => &triangle.paint_texture_3,
                        4 => &triangle.paint_texture_4,
                        5 => &triangle.paint_texture_5,
                        6 => &triangle.paint_texture_6,
                        _ => &triangle.paint_texture_7,
                    }),
            )
        });
    }
    PreparedMesh {
        mesh,
        transform: component_transform.translated(shift),
        init_shift: shift,
    }
}

fn center_shift(vertices: &[[f32; 3]]) -> Point3d {
    let bounds = vertices.iter().fold(
        [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
        |mut bounds, vertex| {
            for axis in 0..3 {
                bounds[0][axis] = bounds[0][axis].min(vertex[axis]);
                bounds[1][axis] = bounds[1][axis].max(vertex[axis]);
            }
            bounds
        },
    );
    // `TriangleMesh::bounding_box` widens float min/max to double before
    // `BoundingBoxf3::center` averages them. Retain this double shift for
    // the volume offset; only the mesh vertex subtraction narrows to f32.
    Point3d::new(
        (f64::from(bounds[0][0]) + f64::from(bounds[1][0])) / 2.0,
        (f64::from(bounds[0][1]) + f64::from(bounds[1][1])) / 2.0,
        (f64::from(bounds[0][2]) + f64::from(bounds[1][2])) / 2.0,
    )
}
