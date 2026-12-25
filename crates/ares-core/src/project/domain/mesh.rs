use super::{super::model_settings::MeshStatistics, Point3d, ProjectVolume, Transform3d};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug)]
pub(super) struct MeshGeometry {
    pub(super) vertices: Vec<Point3d>,
    pub(super) triangles: Vec<[u32; 3]>,
    pub(super) face_properties: Vec<Box<str>>,
    repair_statistics: MeshStatistics,
    scaled_volume: Option<f32>,
    convex_hull: OnceLock<Option<Arc<[[f32; 3]]>>>,
}

impl PartialEq for MeshGeometry {
    fn eq(&self, other: &Self) -> bool {
        self.vertices == other.vertices
            && self.triangles == other.triangles
            && self.face_properties == other.face_properties
            && self.repair_statistics == other.repair_statistics
    }
}

impl MeshGeometry {
    /// Replacement vertices (the originals plus any duplicated by
    /// repair), repair statistics, replacement triangles and face
    /// properties (one per replacement triangle).
    pub(super) fn with_triangles(
        &self,
        vertices: Vec<Point3d>,
        triangles: Vec<[u32; 3]>,
        face_properties: Vec<Box<str>>,
    ) -> Self {
        Self {
            vertices,
            triangles,
            face_properties,
            repair_statistics: self.repair_statistics.clone(),
            scaled_volume: None,
            convex_hull: OnceLock::new(),
        }
    }

    pub(super) fn convex_hull_vertices(&self) -> Option<Arc<[[f32; 3]]>> {
        self.convex_hull
            .get_or_init(|| {
                let input: Vec<_> = self
                    .vertices
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect();
                crate::geometry::convex_hull_3d(&input).map(|hull| Arc::from(hull.vertices))
            })
            .clone()
    }

    /// `TriangleMesh::scale` (`TriangleMesh.cpp:263-285`): scale the cached
    /// volume by `factor^3` before multiplying vertex coordinates in f32.
    pub(super) fn scale_vertices(&mut self, factor: f32) {
        let prev = self.scaled_volume.unwrap_or_else(|| {
            let verts: Vec<[f32; 3]> = self
                .vertices
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect();
            crate::its_volume::its_volume(&verts, self.triangles.iter().copied())
        });
        let next = if prev > 0.0 {
            prev * (factor * factor * factor)
        } else {
            prev
        };
        for vertex in &mut self.vertices {
            *vertex = Point3d::new(
                f64::from(vertex.x as f32 * factor),
                f64::from(vertex.y as f32 * factor),
                f64::from(vertex.z as f32 * factor),
            );
        }
        self.scaled_volume = Some(next);
        self.convex_hull = OnceLock::new();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectMesh {
    pub(super) geometry: Arc<MeshGeometry>,
    pub(crate) supported_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) mmu_segmentation_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) fuzzy_skin_facets: crate::project::facets_annotation::FacetsAnnotation,
    pub(crate) seam_facets: crate::project::facets_annotation::FacetsAnnotation,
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
}

impl ProjectMesh {
    /// Loader mesh-cache identity (`bbs_3mf.cpp` mesh reuse): volumes
    /// cloned from the same cached mesh compare equal for
    /// `shares_print_toolpaths` (`Print.cpp:2211` `mesh_ptr()`).
    pub(in crate::project) fn geometry_identity(&self) -> usize {
        std::ptr::from_ref(self.geometry.as_ref()) as usize
    }

    pub(crate) fn convex_hull_vertices(&self) -> Option<Arc<[[f32; 3]]>> {
        self.geometry.convex_hull_vertices()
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
            geometry: Arc::new(MeshGeometry {
                vertices,
                triangles,
                face_properties,
                repair_statistics,
                scaled_volume: None,
                convex_hull: OnceLock::new(),
            }),
            supported_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            mmu_segmentation_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            fuzzy_skin_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
            seam_facets: crate::project::facets_annotation::FacetsAnnotation::default(),
        }
    }

    pub fn vertices(&self) -> &[Point3d] {
        &self.geometry.vertices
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
        &self.geometry.repair_statistics
    }
    pub(crate) fn cached_volume(&self) -> Option<f32> {
        self.geometry.scaled_volume
    }
    /// Opaque BBS triangle properties, in source-triangle order.
    pub fn face_properties(&self) -> &[Box<str>] {
        &self.geometry.face_properties
    }
}
