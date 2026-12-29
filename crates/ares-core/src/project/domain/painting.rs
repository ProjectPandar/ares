#[cfg(test)]
mod tests {
    use super::super::{Point3d, ProjectMesh, ProjectVolume, ProjectVolumeType, Transform3d};
    use crate::project::facets_annotation::FacetsAnnotation;

    fn painted_volume(vertices: Vec<Point3d>, triangles: Vec<[u32; 3]>) -> ProjectVolume {
        let mut volume = ProjectVolume::new(
            String::new(),
            1,
            ProjectMesh::new(vertices, triangles, Vec::new()),
            Transform3d::IDENTITY,
            (
                String::new(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        let mut facets = FacetsAnnotation::default();
        facets.mapping = vec![(0, 0)];
        facets.codes = vec![4];
        volume.mesh.supported_facets = facets;
        volume
    }

    #[test]
    fn save_painting_requires_non_empty_model_part_mesh() {
        let empty = painted_volume(Vec::new(), Vec::new());
        assert!(empty.save_painting().is_none());
        let nonempty = painted_volume(
            vec![
                Point3d::new(0.0, 0.0, 0.0),
                Point3d::new(1.0, 0.0, 0.0),
                Point3d::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        );
        assert!(nonempty.save_painting().is_some());
    }
}
