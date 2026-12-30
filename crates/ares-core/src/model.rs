use crate::InputFormat;

/// `GLGizmoSimplify.cpp:122` (`its.indices` has one entry per triangle, `admesh/stl.h:233`).
pub(crate) const SIMPLIFY_SUGGESTION_TRIANGLES: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle {
    vertices: [Point3; 3],
}

impl Triangle {
    pub const fn new(vertices: [Point3; 3]) -> Self {
        Self { vertices }
    }

    pub const fn vertices(&self) -> &[Point3; 3] {
        &self.vertices
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZBounds {
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    format: InputFormat,
    triangles: Vec<Triangle>,
}

impl Model {
    pub fn new(format: InputFormat, triangles: Vec<Triangle>) -> Self {
        Self { format, triangles }
    }

    pub const fn format(&self) -> InputFormat {
        self.format
    }

    pub fn triangles(&self) -> &[Triangle] {
        &self.triangles
    }

    /// `add_simplify_suggestion_notification`: one million triangles in the single volume.
    pub fn simplify_suggestion(&self) -> bool {
        self.triangles.len() >= SIMPLIFY_SUGGESTION_TRIANGLES
    }

    /// `ModelVolume::is_splittable` (Model.cpp:2703-2710) on the mesh the
    /// soup welds into (`stl_generate_shared_vertices` encounter-order
    /// indexing, as upstream loads an STL into an indexed mesh).
    pub fn is_splittable(&self) -> bool {
        let mut index: std::collections::HashMap<[u32; 3], u32> = std::collections::HashMap::new();
        let mut triangles = Vec::with_capacity(self.triangles.len());
        for triangle in &self.triangles {
            triangles.push(triangle.vertices().map(|p| {
                let next = index.len() as u32;
                *index.entry(welded_key(&p)).or_insert(next)
            }));
        }
        let vertex_count = index.len();
        crate::mesh_slicer::has_second_patch(&triangles, vertex_count)
    }

    pub fn z_bounds(&self) -> Option<ZBounds> {
        let mut vertices = self
            .triangles
            .iter()
            .flat_map(|triangle| triangle.vertices().iter());
        let first = vertices.next()?;
        if !first.z.is_finite() {
            return None;
        }
        let mut min = first.z;
        let mut max = first.z;
        for vertex in vertices {
            if !vertex.z.is_finite() {
                return None;
            }
            min = min.min(vertex.z);
            max = max.max(vertex.z);
        }
        Some(ZBounds { min, max })
    }
}

fn welded_key(point: &Point3) -> [u32; 3] {
    [point.x, point.y, point.z].map(|value| if value == 0.0 { 0 } else { value.to_bits() })
}
