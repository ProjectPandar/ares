//! Mesh data shared by the volumes cloned from one source, with the convex hull derived from
//! its vertices (`ModelVolume::m_convex_hull`, `Model.cpp:2811-2815,2846-2894`).

use std::sync::{Arc, Mutex, OnceLock};

use crate::{
    Transform3d,
    arrangement::SCALING_FACTOR,
    geometry::{ConvexHull3d, Point, convex_hull, convex_hull_3d},
    project::{domain::Point3d, model_settings::MeshStatistics},
};

type Hull2dCache = Option<([f64; 9], Vec<[i64; 2]>)>;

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
    /// Cached 2D projection of the 3D hull for one linear transform (`ModelVolume::m_cached_2d_polygon`).
    hull_2d: Arc<Mutex<Hull2dCache>>,
    face_topology: OnceLock<FaceTopology>,
    pre_center_hull: Option<PreCenterHull>,
    local_bounds: OnceLock<Option<([f64; 3], [f64; 3])>>,
    raw_vertices: Option<Arc<[[f32; 3]]>>,
}

#[derive(Clone, Copy, Debug)]
struct FaceTopology {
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
            hull_2d: Arc::new(Mutex::new(None)),
            face_topology: OnceLock::new(),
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
            hull_2d: Arc::new(Mutex::new(None)),
            face_topology: OnceLock::new(),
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
        self.clear_convex_hull();
    }

    /// AMF and 3MF recalculate the hull from the centered mesh
    /// (`bbs_3mf.cpp:5364,5573`, `AMF.cpp:677`).
    pub(in crate::project::domain) fn clear_pre_center_hull(&mut self) {
        self.pre_center_hull = None;
        self.clear_convex_hull();
    }

    pub(in crate::project::domain) fn vertices(&self) -> &[Point3d] {
        &self.vertices
    }

    pub(in crate::project::domain) fn vertices_mut(&mut self) -> &mut [Point3d] {
        self.clear_convex_hull();
        self.pre_center_hull = None;
        self.local_bounds = OnceLock::new();
        &mut self.vertices
    }

    /// `TriangleMesh::scale` on the shared float vertices. The cached hull is deliberately
    /// left unchanged: a sharer without an own hull keeps it until its conversion visit.
    pub(in crate::project::domain) fn scale(&mut self, factor: f32) {
        self.local_bounds = OnceLock::new();
        self.clear_hull_2d();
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

    fn face_topology(&self) -> FaceTopology {
        *self.face_topology.get_or_init(|| {
            let neighbors = crate::mesh_slicer::opposite_face_neighbors(&self.triangles);
            FaceTopology {
                open_edges: crate::mesh_slicer::open_edges_from_neighbors(&neighbors),
                splittable: crate::mesh_slicer::has_second_patch_from_neighbors(&neighbors),
            }
        })
    }

    pub(super) fn open_edges(&self) -> usize {
        self.face_topology().open_edges
    }

    /// `ModelVolume::is_splittable` (`Model.cpp:2703-2710`): a second disconnected patch in the
    /// triangle topology, cached until the triangle geometry is replaced.
    pub(super) fn is_splittable(&self) -> bool {
        self.face_topology().splittable
    }

    /// Local f64 vertex bounds used for exact instance boxes
    /// (`ModelObject::instance_bounding_box`, `Model.cpp:1778-1796`).
    pub(super) fn local_bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        *self
            .local_bounds
            .get_or_init(|| vertex_bounds(&self.vertices))
    }

    fn clear_convex_hull(&mut self) {
        self.convex_hull = OnceLock::new();
        self.clear_hull_2d();
    }

    fn clear_hull_2d(&self) {
        if let Ok(mut cache) = self.hull_2d.lock() {
            *cache = None;
        }
    }

    /// `ModelVolume::calculate_convex_hull_2d` / `get_convex_hull_2d`: the projected 2D hull
    /// without translation, cached for the current linear transform (`m_cached_2d_polygon`).
    pub(super) fn projected_convex_hull_2d(&self, linear: Transform3d) -> Option<Vec<[i64; 2]>> {
        let rows = linear.as_matrix();
        let key = [
            rows[0][0], rows[0][1], rows[0][2], rows[1][0], rows[1][1], rows[1][2], rows[2][0],
            rows[2][1], rows[2][2],
        ];
        if let Ok(cache) = self.hull_2d.lock()
            && let Some((cached, points)) = cache.as_ref()
            && *cached == key
        {
            return Some(points.clone());
        }
        let hull = self.convex_hull_3d()?;
        let projected: Vec<Point> = hull
            .vertices
            .iter()
            .map(|&[x, y, z]| {
                let p =
                    linear.transform_point(Point3d::new(f64::from(x), f64::from(y), f64::from(z)));
                Point::new((p.x / SCALING_FACTOR) as i64, (p.y / SCALING_FACTOR) as i64)
            })
            .collect();
        let points: Vec<[i64; 2]> = convex_hull(&projected)
            .into_iter()
            .map(|point| [point.x(), point.y()])
            .collect();
        if let Ok(mut cache) = self.hull_2d.lock() {
            *cache = Some((key, points.clone()));
        }
        Some(points)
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
