use super::{
    super::model_settings::MeshStatistics, PaintChannel, Point3d, ProjectVolume, Transform3d,
};
use crate::geometry::{ConvexHull3d, convex_hull_3d};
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
    /// Per-volume hull snapshot (`ModelVolume::m_convex_hull`) taken before
    /// unit conversion first mutates shared geometry. `None` shares the
    /// geometry's cached hull.
    own_hull: Option<Arc<ConvexHull3d>>,
}

impl ProjectVolume {
    pub fn convex_hull_failed(&self) -> bool {
        self.mesh.triangles().len() > 1 && self.mesh.convex_hull_3d().is_none()
    }

    pub(crate) fn on_bed_transform(&self) -> Transform3d {
        let [a, b, c, shift] = self.transform.as_matrix()[2];
        let mut min_z = f64::MAX;
        for vertex in self.mesh.vertices() {
            let z = a * vertex.x + b * vertex.y + c * vertex.z;
            if z < min_z {
                min_z = z;
            }
        }
        let ground_z = -(min_z + shift);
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

    pub(crate) fn use_centered_convex_hull(&mut self) {
        self.mesh.clear_pre_center_hull();
        self.mesh.clear_own_hull();
    }
}

impl ProjectMesh {
    /// `TriangleMesh::bounding_box().transformed(trafo)` (`3DScene.cpp:488-493`):
    /// the local float-vertex box corners through the transform, so the box is
    /// taken before transforming.
    pub(crate) fn transformed_bounding_box(
        &self,
        transform: Transform3d,
    ) -> Option<([f64; 3], [f64; 3])> {
        let vertices = self.vertices();
        if vertices.is_empty() {
            return None;
        }
        let mut local_min = [f64::MAX; 3];
        let mut local_max = [f64::MIN; 3];
        for vertex in vertices {
            let point = [
                f64::from(vertex.x as f32),
                f64::from(vertex.y as f32),
                f64::from(vertex.z as f32),
            ];
            for axis in 0..3 {
                local_min[axis] = local_min[axis].min(point[axis]);
                local_max[axis] = local_max[axis].max(point[axis]);
            }
        }
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for corner in 0..8 {
            let point = Point3d::new(
                if corner & 1 == 0 {
                    local_min[0]
                } else {
                    local_max[0]
                },
                if corner & 2 == 0 {
                    local_min[1]
                } else {
                    local_max[1]
                },
                if corner & 4 == 0 {
                    local_min[2]
                } else {
                    local_max[2]
                },
            );
            let p = transform.transform_point(point);
            for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        Some((min, max))
    }
    /// The volume's projected 2D hull without translation, reusing the geometry cache when
    /// this volume has no own hull snapshot.
    pub(crate) fn projected_convex_hull_2d(&self, linear: Transform3d) -> Option<Vec<[i64; 2]>> {
        if self.own_hull.is_none() {
            return self.geometry.projected_convex_hull_2d(linear);
        }
        let hull = self.own_hull.as_deref()?;
        let projected: Vec<crate::geometry::Point> = hull
            .vertices
            .iter()
            .map(|&[x, y, z]| {
                let p =
                    linear.transform_point(Point3d::new(f64::from(x), f64::from(y), f64::from(z)));
                crate::geometry::Point::new(
                    (p.x / crate::arrangement::SCALING_FACTOR) as i64,
                    (p.y / crate::arrangement::SCALING_FACTOR) as i64,
                )
            })
            .collect();
        Some(
            crate::geometry::convex_hull(&projected)
                .into_iter()
                .map(|point| [point.x(), point.y()])
                .collect(),
        )
    }

    /// Loader mesh-cache identity (`bbs_3mf.cpp` mesh reuse): volumes
    /// cloned from the same cached mesh compare equal for
    /// `shares_print_toolpaths` (`Print.cpp:2211` `mesh_ptr()`).
    pub(crate) fn geometry_identity(&self) -> usize {
        std::ptr::from_ref(self.geometry.as_ref()) as usize
    }

    pub(crate) fn set_raw_vertices(&mut self, vertices: Vec<[f32; 3]>) {
        Arc::make_mut(&mut self.geometry).set_raw_vertices(vertices);
    }

    pub(crate) fn set_pre_center_hull(&mut self, vertices: Vec<[f32; 3]>, shift: [f32; 3]) {
        Arc::make_mut(&mut self.geometry).set_pre_center_hull(vertices, shift);
    }

    pub(crate) fn clear_pre_center_hull(&mut self) {
        Arc::make_mut(&mut self.geometry).clear_pre_center_hull();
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
            own_hull: None,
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

    /// The hull of this volume's mesh: its own snapshot after conversion, otherwise the shared
    /// geometry's cached hull (`ModelVolume::m_convex_hull`).
    pub(crate) fn convex_hull_3d(&self) -> Option<&ConvexHull3d> {
        match &self.own_hull {
            Some(hull) => Some(hull),
            None => self.geometry.convex_hull_3d(),
        }
    }

    pub(in crate::project::domain) fn has_own_hull(&self) -> bool {
        self.own_hull.is_some()
    }

    pub(in crate::project::domain) fn shared_hull_snapshot(&self) -> Option<Arc<ConvexHull3d>> {
        self.geometry.convex_hull_3d().cloned().map(Arc::new)
    }

    pub(in crate::project::domain) fn set_own_hull(&mut self, hull: Arc<ConvexHull3d>) {
        self.own_hull = Some(hull);
    }

    /// `ModelVolume::scale_geometry_after_creation`: scale this volume's own hull once; when the
    /// volume had no hull, recompute it from the current (already scaled) mesh.
    pub(in crate::project::domain) fn scale_own_hull(&mut self, factor: f32) {
        if let Some(hull) = self.own_hull.as_mut() {
            let hull = Arc::make_mut(hull);
            for axis in hull.vertices.iter_mut().flatten() {
                *axis *= factor;
            }
        } else {
            let points: Vec<_> = self
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            if let Some(hull) = convex_hull_3d(&points) {
                self.own_hull = Some(Arc::new(hull));
            }
        }
    }

    pub(in crate::project::domain) fn clear_own_hull(&mut self) {
        self.own_hull = None;
    }

    /// `Plater::clear_before_change_mesh`: resets support, seam, colour and fuzzy-skin painting.
    pub(crate) fn clear_painting(&mut self) -> bool {
        let removed = self.has_painted_facets();
        self.supported_facets = Default::default();
        self.seam_facets = Default::default();
        self.mmu_segmentation_facets = Default::default();
        self.fuzzy_skin_facets = Default::default();
        removed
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

    pub(crate) fn paint_annotation(
        &self,
        channel: PaintChannel,
    ) -> &crate::project::facets_annotation::FacetsAnnotation {
        match channel {
            PaintChannel::Color => &self.mmu_segmentation_facets,
            PaintChannel::Support => &self.supported_facets,
            PaintChannel::Seam => &self.seam_facets,
            PaintChannel::Fuzzy => &self.fuzzy_skin_facets,
        }
    }

    pub(crate) fn paint_annotation_mut(
        &mut self,
        channel: PaintChannel,
    ) -> &mut crate::project::facets_annotation::FacetsAnnotation {
        match channel {
            PaintChannel::Color => &mut self.mmu_segmentation_facets,
            PaintChannel::Support => &mut self.supported_facets,
            PaintChannel::Seam => &mut self.seam_facets,
            PaintChannel::Fuzzy => &mut self.fuzzy_skin_facets,
        }
    }

    pub(crate) fn clear_painted_facets(&mut self) {
        self.supported_facets = crate::project::facets_annotation::FacetsAnnotation::default();
        self.mmu_segmentation_facets =
            crate::project::facets_annotation::FacetsAnnotation::default();
        self.fuzzy_skin_facets = crate::project::facets_annotation::FacetsAnnotation::default();
        self.seam_facets = crate::project::facets_annotation::FacetsAnnotation::default();
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.geometry.triangles
    }
    /// `ModelVolume::is_splittable` (`Model.cpp:2703-2710`), cached on the shared geometry.
    pub fn is_splittable(&self) -> bool {
        self.geometry.is_splittable()
    }
    pub(crate) fn local_bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        self.geometry.local_bounds()
    }
    pub(crate) fn repair_statistics(&self) -> &MeshStatistics {
        self.geometry.repair_statistics()
    }
    pub(crate) fn open_edges(&self) -> usize {
        self.geometry.open_edges()
    }
    /// Opaque BBS triangle properties, in source-triangle order.
    pub fn face_properties(&self) -> &[Box<str>] {
        &self.geometry.face_properties
    }
}
