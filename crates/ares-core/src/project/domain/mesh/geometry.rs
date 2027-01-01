//! Mesh data shared by the volumes cloned from one source, with the convex hull derived from
//! its vertices (`ModelVolume::m_convex_hull`, `Model.cpp:2811-2815,2846-2894`).

use std::sync::{Arc, OnceLock};

use crate::{
    geometry::{ConvexHull3d, convex_hull_3d},
    project::{domain::Point3d, model_settings::MeshStatistics},
};

#[derive(Clone, Debug)]
pub(in crate::project::domain) struct MeshGeometry {
    vertices: Vec<Point3d>,
    pub(in crate::project::domain) triangles: Vec<[u32; 3]>,
    pub(in crate::project::domain) face_properties: Vec<Box<str>>,
    repair_statistics: MeshStatistics,
    /// Hull of `vertices`, computed on first use. `vertices_mut` changes the vertices and
    /// drops it; `scale` changes the vertices but keeps it, so a sharer without an own hull
    /// keeps the pre-conversion hull state until its own conversion visit.
    convex_hull: OnceLock<Option<ConvexHull3d>>,
    topology: OnceLock<MeshTopology>,
    pre_center_hull: Option<PreCenterHull>,
    local_bounds: OnceLock<Option<([f64; 3], [f64; 3])>>,
    raw_vertices: Option<Arc<[[f32; 3]]>>,
}

#[derive(Clone, Copy, Debug)]
struct MeshTopology {
    open_edges: usize,
    splittable: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct PreCenterHull {
    vertices: Arc<[[f32; 3]]>,
    shift: [f32; 3],
}

fn shift_hull(hull: &mut ConvexHull3d, shift: [f32; 3]) {
    for vertex in &mut hull.vertices {
        for (axis, value) in vertex.iter_mut().enumerate() {
            *value -= shift[axis];
        }
    }
}

fn vertex_bounds(vertices: &[Point3d]) -> Option<([f64; 3], [f64; 3])> {
    let first = vertices.first()?;
    let mut min = [first.x, first.y, first.z];
    let mut max = min;
    for vertex in &vertices[1..] {
        let values = [vertex.x, vertex.y, vertex.z];
        for (axis, value) in values.into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    Some((min, max))
}

impl PartialEq for MeshGeometry {
    fn eq(&self, other: &Self) -> bool {
        self.vertices == other.vertices
            && self.triangles == other.triangles
            && self.face_properties == other.face_properties
            && self.repair_statistics == other.repair_statistics
            && self.pre_center_hull == other.pre_center_hull
            && self.raw_vertices == other.raw_vertices
    }
}

impl MeshGeometry {
    pub(super) fn new(
        vertices: Vec<Point3d>,
        triangles: Vec<[u32; 3]>,
        face_properties: Vec<Box<str>>,
        repair_statistics: MeshStatistics,
    ) -> Self {
        Self {
            vertices,
            triangles,
            face_properties,
            repair_statistics,
            convex_hull: OnceLock::new(),
            topology: OnceLock::new(),
            pre_center_hull: None,
            local_bounds: OnceLock::new(),
            raw_vertices: None,
        }
    }

    /// Replacement vertices (the originals plus any duplicated by
    /// repair), repair statistics, replacement triangles and face
    /// properties (one per replacement triangle).
    pub(in crate::project::domain) fn with_triangles(
        &self,
        vertices: Vec<Point3d>,
        triangles: Vec<[u32; 3]>,
        face_properties: Vec<Box<str>>,
    ) -> Self {
        Self {
            vertices,
            triangles,
            face_properties,
            // `TriangleMesh(std::move(result))` (MeshRepair.cpp:1218) has fresh stats.
            repair_statistics: MeshStatistics::default(),
            convex_hull: OnceLock::new(),
            topology: OnceLock::new(),
            pre_center_hull: None,
            local_bounds: OnceLock::new(),
            raw_vertices: self.raw_vertices.clone(),
        }
    }

    pub(super) fn set_raw_vertices(&mut self, vertices: Vec<[f32; 3]>) {
        self.raw_vertices = Some(Arc::from(vertices));
    }

    /// `ModelVolume(ModelObject*, const TriangleMesh&)` computes the hull
    /// on the mesh before `center_geometry_after_creation`, then translates
    /// the cached hull by the float centering shift (`Model.cpp:2793-2804`).
    pub(super) fn set_pre_center_hull(&mut self, vertices: Vec<[f32; 3]>, shift: [f32; 3]) {
        self.pre_center_hull = Some(PreCenterHull {
            vertices: Arc::from(vertices),
            shift,
        });
        self.convex_hull = OnceLock::new();
    }

    /// AMF and 3MF recalculate the hull from the centered mesh
    /// (`bbs_3mf.cpp:5364,5573`, `AMF.cpp:677`).
    pub(in crate::project::domain) fn clear_pre_center_hull(&mut self) {
        self.pre_center_hull = None;
        self.convex_hull = OnceLock::new();
    }

    pub(in crate::project::domain) fn vertices(&self) -> &[Point3d] {
        &self.vertices
    }

    pub(in crate::project::domain) fn vertices_mut(&mut self) -> &mut [Point3d] {
        self.convex_hull = OnceLock::new();
        self.pre_center_hull = None;
        self.topology = OnceLock::new();
        self.local_bounds = OnceLock::new();
        &mut self.vertices
    }

    /// `TriangleMesh::scale` on the shared float vertices. The cached hull is deliberately
    /// left unchanged: a sharer without an own hull keeps it until its conversion visit.
    pub(in crate::project::domain) fn scale(&mut self, factor: f32) {
        self.local_bounds = OnceLock::new();
        for vertex in &mut self.vertices {
            *vertex = Point3d::new(
                f64::from(vertex.x as f32 * factor),
                f64::from(vertex.y as f32 * factor),
                f64::from(vertex.z as f32 * factor),
            );
        }
    }

    pub(super) fn repair_statistics(&self) -> &MeshStatistics {
        &self.repair_statistics
    }

    fn topology(&self) -> MeshTopology {
        *self.topology.get_or_init(|| {
            let neighbors =
                crate::mesh_slicer::opposite_face_neighbors(&self.triangles, self.vertices.len());
            MeshTopology {
                open_edges: crate::mesh_slicer::open_edges_from_neighbors(&neighbors),
                splittable: crate::mesh_slicer::has_second_patch_from_neighbors(&neighbors),
            }
        })
    }

    pub(super) fn open_edges(&self) -> usize {
        self.topology().open_edges
    }

    /// `ModelVolume::is_splittable` (`Model.cpp:2703-2710`): a second disconnected patch in the
    /// triangle topology, cached until triangle or vertex geometry is replaced.
    pub(super) fn is_splittable(&self) -> bool {
        self.topology().splittable
    }

    /// Local f64 vertex bounds used for exact instance boxes
    /// (`ModelObject::instance_bounding_box`, `Model.cpp:1778-1796`).
    pub(super) fn local_bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        *self
            .local_bounds
            .get_or_init(|| vertex_bounds(&self.vertices))
    }

    /// `TriangleMesh::convex_hull_3d` of the float vertices; none for a flat or non-finite mesh.
    pub(super) fn convex_hull_3d(&self) -> Option<&ConvexHull3d> {
        let pre_center = self.pre_center_hull.as_ref();
        self.convex_hull
            .get_or_init(|| {
                if let Some(pre_center) = pre_center {
                    let mut hull = convex_hull_3d(&pre_center.vertices)?;
                    shift_hull(&mut hull, pre_center.shift);
                    return Some(hull);
                }
                let points: Vec<_> = self
                    .vertices
                    .iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect();
                convex_hull_3d(&points)
            })
            .as_ref()
    }
}
