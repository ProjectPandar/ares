use super::{super::model_settings::MeshStatistics, Point3d, ProjectVolume, Transform3d};
use std::sync::Arc;

mod geometry;
pub(super) use geometry::MeshGeometry;

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectMesh {
    pub(super) geometry: Arc<MeshGeometry>,
    pub(crate) supported_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) mmu_segmentation_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) fuzzy_skin_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) seam_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) stats_volume: Option<f32>,
}

impl ProjectVolume {
    pub(crate) fn on_bed_transform(&self) -> Transform3d {
        let min_z = self
            .mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.z)
            .fold(f64::INFINITY, f64::min);
        let ground_z = -(min_z + self.transform.to_column_major()[14]);
        Transform3d::IDENTITY.pretranslated(Point3d::new(0., 0., ground_z))
    }
}

impl ProjectVolume {
    pub(crate) fn set_mmu_segmentation_facets(
        &mut self,
        facets: crate::project::facets_annotation::FacetsAnnotation,
    ) {
        self.mesh.mmu_segmentation_facets = facets;
    }

    pub(crate) fn set_stats_volume(&mut self, volume: f32) {
        self.mesh.stats_volume = Some(volume);
    }
}

impl ProjectMesh {
    /// Loader mesh-cache identity (`bbs_3mf.cpp` mesh reuse): volumes
    /// cloned from the same cached mesh compare equal for
    /// `shares_print_toolpaths` (`Print.cpp:2211` `mesh_ptr()`).
    pub(in crate::project) fn geometry_identity(&self) -> usize {
        std::ptr::from_ref(self.geometry.as_ref()) as usize
    }

    pub(crate) fn raw_vertices(&self) -> Option<Arc<[[f32; 3]]>> {
        self.geometry.raw_vertices()
    }

    pub(crate) fn set_raw_vertices(&mut self, vertices: Vec<[f32; 3]>) {
        Arc::make_mut(&mut self.geometry).set_raw_vertices(vertices);
    }
    pub(crate) fn new(
        vertices: Vec<Point3d>,
        triangles: Vec<[u32; 3]>,
        face_properties: Vec<Box<str>>,
    ) -> Self {
        Self::new_with_repair_statistics(
            vertices,
            triangles,
            face_properties,
            MeshStatistics::default(),
        )
    }

    pub(crate) fn new_with_repair_statistics(
        vertices: Vec<Point3d>,
        triangles: Vec<[u32; 3]>,
        face_properties: Vec<Box<str>>,
        repair_statistics: MeshStatistics,
    ) -> Self {
        Self {
            geometry: Arc::new(MeshGeometry::new(
                vertices,
                triangles,
                face_properties,
                repair_statistics,
            )),
            supported_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            mmu_segmentation_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            fuzzy_skin_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            seam_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            stats_volume: None,
        }
    }

    pub(crate) fn stats_volume(&self) -> f32 {
        self.stats_volume.unwrap_or_else(|| {
            let vertices: Vec<[f32; 3]> = self
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect();
            crate::its_volume::its_volume(&vertices, self.triangles().iter().copied())
        })
    }

    pub(crate) fn scale_stats_volume(&mut self, factor: f32) {
        let current = self.stats_volume();
        self.stats_volume = Some(if current > 0.0 {
            current * (factor * factor * factor)
        } else {
            current
        });
    }

    pub fn vertices(&self) -> &[Point3d] {
        self.geometry.vertices()
    }

    /// The hull of this mesh, computed once and kept with the shared geometry.
    pub(crate) fn convex_hull_3d(&self) -> Option<&crate::geometry::ConvexHull3d> {
        self.geometry.convex_hull_3d()
    }

    pub(crate) fn has_painted_facets(&self) -> bool {
        [
            &self.supported_facets,
            &self.mmu_segmentation_facets,
            &self.fuzzy_skin_facets,
            &self.seam_facets,
        ]
        .into_iter()
        .any(|facets| !facets.mapping.is_empty() || !facets.codes.is_empty())
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.geometry.triangles
    }
    pub(crate) fn repair_statistics(&self) -> &MeshStatistics {
        self.geometry.repair_statistics()
    }
    /// Opaque BBS triangle properties, in source-triangle order.
    pub fn face_properties(&self) -> &[Box<str>] {
        &self.geometry.face_properties
    }
}
