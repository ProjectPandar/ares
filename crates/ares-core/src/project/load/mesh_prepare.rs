use crate::project::{
    Point3d, ProjectMesh, indexed_winding,
    model_settings::MeshStatistics,
    model_xml::{ModelUnit, StreamedMesh},
    transform::Transform3d,
};

pub(super) struct PreparedMesh {
    pub(super) mesh: ProjectMesh,
    pub(super) transform: Transform3d,
    pub(super) init_shift: Point3d,
}

pub(super) fn prepare(
    source: &StreamedMesh,
    unit: ModelUnit,
    component_transform: Transform3d,
    repair_statistics: MeshStatistics,
) -> PreparedMesh {
    let factor = unit.millimeter_factor();
    let mut vertices = source
        .vertices
        .iter()
        .map(|vertex| [vertex[0] * factor, vertex[1] * factor, vertex[2] * factor])
        .collect::<Vec<_>>();
    let mut triangles = source.triangles.clone();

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
        source.face_properties.clone(),
        repair_statistics,
    );
    mesh.stats_volume = Some(pre_center_volume);
    if let Some(raw_vertices) = raw_vertices {
        mesh.set_raw_vertices(raw_vertices);
    }
    mesh.supported_facets = source.supported.clone().finish();
    mesh.mmu_segmentation_facets = source.mmu.clone().finish();
    mesh.fuzzy_skin_facets = source.fuzzy.clone().finish();
    mesh.seam_facets = source.seam.clone().finish();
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
