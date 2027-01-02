//! TriangleSelector.cpp::deserialize / get_facets / get_facets_strict.

use crate::{ProjectMesh, SliceError, mesh_slicer::index_mesh_edges};

mod brush;
mod brush_geometry;
mod cursor;
mod height_range;
mod neighbors;
mod paint;
mod patch;
mod remap;
mod select;
mod split;
mod strict;

pub(crate) use brush::{BrushCursor, BrushKind};
pub(crate) use height_range::HeightRangeCursor;
pub(crate) use remap::{closest_facet, remap_painting, remap_painting_onto};

pub(crate) type Vector = [f32; 3];

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scale(a: Vector, scalar: f32) -> Vector {
    [a[0] * scalar, a[1] * scalar, a[2] * scalar]
}

/// Eigen `Vec3f::squaredNorm()` reduction order (`Core/Dot.h:23-25`,
/// `Core/Redux.h:104-106`): `x*x + (y*y + z*z)`.
pub(super) fn squared_norm(value: Vector) -> f32 {
    value[0] * value[0] + (value[1] * value[1] + value[2] * value[2])
}

/// Eigen `Vec3f::normalized()` (`Core/Dot.h:91-102`): zero vectors are
/// returned unchanged. Callers mirror `its_face_normal`
/// (`TriangleMesh.hpp:349-352`), `TriangleSelector.cpp:2119` and
/// `ParametrizedLine::Through` (`Geometry/ParametrizedLine.h:63-65`).
fn normalized(value: Vector) -> Vector {
    let squared = squared_norm(value);
    if squared > 0.0 {
        let length = squared.sqrt();
        value.map(|component| component / length)
    } else {
        value
    }
}

fn face_normal(vertices: &[[f32; 3]], face: [u32; 3]) -> Vector {
    let [a, b, c] = face.map(|index| vertices[index as usize]);
    normalized(normalized(cross(sub(b, a), sub(c, b))))
}

#[derive(Clone, Copy)]
pub(crate) struct Triangle {
    vertices: [u32; 3],
    source_triangle: usize,
    code: u8,
    state: u8,
    children: [usize; 4],
}

impl Triangle {
    fn new(vertices: [u32; 3], source_triangle: usize, state: u8) -> Self {
        Self {
            vertices,
            source_triangle,
            code: 0,
            state,
            children: [0; 4],
        }
    }

    fn splits(self) -> usize {
        usize::from(self.code & 3)
    }

    fn special(self) -> usize {
        usize::from(self.code >> 2)
    }
}

pub(crate) struct SelectedFacets {
    pub(crate) vertices: Vec<[f32; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) source_triangles: Vec<usize>,
}

pub(crate) struct Selector {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<Triangle>,
    face_neighbors: Vec<[Option<usize>; 3]>,
    face_normals: Vec<Vector>,
    edge_limit_sqr: f32,
    old_cursor_radius_sqr: f32,
    max_state: u8,
}

enum DecodeWork {
    Read(usize, [Option<usize>; 3]),
    Child(usize, [Option<usize>; 3], usize),
}

fn decode_step(
    selector: &mut Selector,
    codes: &[u8],
    cursor: &mut usize,
    work: DecodeWork,
    pending: &mut Vec<DecodeWork>,
) {
    let (index, neighbors) = match work {
        DecodeWork::Read(index, neighbors) => (index, neighbors),
        DecodeWork::Child(parent, neighbors, child) => {
            let triangle = selector.triangles[parent];
            let child_neighbors = selector.child_neighbors(triangle, neighbors, child);
            if child != 0 {
                pending.push(DecodeWork::Child(parent, neighbors, child - 1));
            }
            pending.push(DecodeWork::Read(triangle.children[child], child_neighbors));
            return;
        }
    };
    let code = codes[*cursor];
    *cursor += 1;
    selector.triangles[index].code = code;
    if code & 3 != 0 {
        selector.perform_split(index, neighbors);
        let triangle = selector.triangles[index];
        pending.push(DecodeWork::Child(index, neighbors, triangle.splits()));
        return;
    }
    let state = super::leaf_state(code, codes, cursor).expect("validated facet state");
    // TriangleSelector.cpp:1894-1900: states above the channel's max EBT become NONE.
    selector.triangles[index].state = if state > selector.max_state { 0 } else { state };
}

struct StrictExport {
    triangles: Vec<[u32; 3]>,
    sources: Vec<usize>,
    pending: Vec<(usize, [Option<usize>; 3])>,
}

fn export_step(
    selector: &Selector,
    frame: (usize, [Option<usize>; 3]),
    state: u8,
    export: &mut StrictExport,
) {
    let (index, neighbors) = frame;
    let triangle = selector.triangles[index];
    if triangle.splits() == 0 {
        if triangle.state == state {
            let before = export.triangles.len();
            selector.split_tjoints(triangle.vertices, neighbors, &mut export.triangles);
            export.sources.extend(std::iter::repeat_n(
                triangle.source_triangle,
                export.triangles.len() - before,
            ));
        }
        return;
    }
    for child in (0..=triangle.splits()).rev() {
        export.pending.push((
            triangle.children[child],
            selector.child_neighbors(triangle, neighbors, child),
        ));
    }
}

impl Selector {
    pub(super) fn from_geometry(
        vertices: Vec<[f32; 3]>,
        triangles: &[[u32; 3]],
    ) -> Result<Self, SliceError> {
        let topology = index_mesh_edges(triangles)?;
        let face_normals = triangles
            .iter()
            .map(|&face| face_normal(&vertices, face))
            .collect();
        Ok(Self {
            vertices,
            triangles: triangles
                .iter()
                .copied()
                .enumerate()
                .map(|(source, vertices)| Triangle::new(vertices, source, 0))
                .collect(),
            face_neighbors: topology.build_face_neighbors(),
            face_normals,
            edge_limit_sqr: 1.0,
            old_cursor_radius_sqr: 0.0,
            max_state: super::SELECTOR_MAX_STATE,
        })
    }

    pub(crate) fn deserialize(
        mesh: &ProjectMesh,
        annotation: &super::FacetsAnnotation,
    ) -> Result<Self, SliceError> {
        Self::deserialize_limited(mesh, annotation, super::SELECTOR_MAX_STATE)
    }

    pub(crate) fn deserialize_limited(
        mesh: &ProjectMesh,
        annotation: &super::FacetsAnnotation,
        max_state: u8,
    ) -> Result<Self, SliceError> {
        let mut selector = Self::from_geometry(
            mesh.vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect(),
            mesh.triangles(),
        )?;
        selector.max_state = max_state;
        // TriangleSelector.cpp:1822-1827: an out-of-range source triangle ignores the
        // whole painting instead of applying part of it.
        if annotation
            .mapping
            .iter()
            .all(|&(triangle, _)| triangle < mesh.triangles().len())
        {
            selector.decode(annotation);
        }
        Ok(selector)
    }

    pub(crate) fn deserialize_limited_with_edge_limit(
        mesh: &ProjectMesh,
        annotation: &super::FacetsAnnotation,
        (max_state, edge_limit): (u8, f32),
    ) -> Result<Self, SliceError> {
        let mut selector = Self::deserialize_limited(mesh, annotation, max_state)?;
        selector.edge_limit_sqr = edge_limit * edge_limit;
        Ok(selector)
    }

    pub(super) fn decode(&mut self, annotation: &super::FacetsAnnotation) {
        self.triangles.reserve(annotation.codes.len());
        let mut decode = Vec::new();
        for &(root, offset) in &annotation.mapping {
            let mut cursor = offset;
            decode.push(DecodeWork::Read(root, self.face_neighbors[root]));
            while let Some(work) = decode.pop() {
                decode_step(self, &annotation.codes, &mut cursor, work, &mut decode);
            }
        }
    }

    pub(crate) fn facet_states(&self) -> Vec<u8> {
        self.face_neighbors
            .iter()
            .enumerate()
            .map(|(root, _)| {
                let triangle = self.triangles[root];
                if triangle.splits() == 0 {
                    triangle.state
                } else {
                    0
                }
            })
            .collect()
    }

    pub(crate) fn strict_facets(&self, state: u8) -> SelectedFacets {
        let mut export = StrictExport {
            triangles: Vec::new(),
            sources: Vec::new(),
            pending: Vec::new(),
        };
        for (root, &neighbors) in self.face_neighbors.iter().enumerate() {
            export.pending.push((root, neighbors));
            while let Some(frame) = export.pending.pop() {
                export_step(self, frame, state, &mut export);
            }
        }
        let mut triangles = export.triangles;
        let source_triangles = export.sources;
        // get_facets_strict retains vertices referenced by all selector leaves,
        // not just vertices referenced by this selected state.
        let mut referenced = vec![false; self.vertices.len()];
        for vertex in self
            .triangles
            .iter()
            .filter(|triangle| triangle.splits() == 0)
            .flat_map(|triangle| triangle.vertices)
        {
            referenced[vertex as usize] = true;
        }
        let mut mapping = vec![0; self.vertices.len()];
        let mut vertices = Vec::new();
        for (index, &point) in self.vertices.iter().enumerate() {
            if referenced[index] {
                mapping[index] = vertices.len() as u32;
                vertices.push(point);
            }
        }
        for triangle in &mut triangles {
            *triangle = triangle.map(|vertex| mapping[vertex as usize]);
        }
        SelectedFacets {
            vertices,
            triangles,
            source_triangles,
        }
    }

    /// TriangleSelector.cpp1474–1493: ordinary leaves, in selector storage order.
    pub(crate) fn ordinary_facets(&self, state: u8) -> SelectedFacets {
        let mut reachable = vec![false; self.triangles.len()];
        let mut stack: Vec<_> = (0..self.face_neighbors.len()).collect();
        while let Some(index) = stack.pop() {
            if reachable[index] {
                continue;
            }
            reachable[index] = true;
            let triangle = self.triangles[index];
            if triangle.splits() != 0 {
                stack.extend(&triangle.children[..=triangle.splits()]);
            }
        }
        let mut mapping = vec![u32::MAX; self.vertices.len()];
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        let mut map_vertex = |index: u32| {
            let index = index as usize;
            if mapping[index] == u32::MAX {
                mapping[index] = vertices.len() as u32;
                vertices.push(self.vertices[index]);
            }
            mapping[index]
        };
        for (index, triangle) in self.triangles.iter().enumerate() {
            if reachable[index] && triangle.splits() == 0 && triangle.state == state {
                triangles.push(triangle.vertices.map(&mut map_vertex));
            }
        }
        SelectedFacets {
            vertices,
            triangles,
            source_triangles: Vec::new(),
        }
    }
}

impl Selector {
    /// Painted leaves of states 1..=max_state grouped by state, for the viewport overlay; NONE leaves are drawn by
    /// the part's own mesh, so only painted leaves are emitted. One reachable-tree walk, no state-0 output.
    pub(crate) fn painted_facets(&self, max_state: u8) -> (Vec<u32>, Vec<f32>) {
        let mut counts = vec![0u32; usize::from(max_state) + 1];
        let mut buckets = vec![Vec::new(); usize::from(max_state) + 1];
        let mut stack: Vec<usize> = (0..self.face_neighbors.len()).collect();
        while let Some(index) = stack.pop() {
            let triangle = self.triangles[index];
            let splits = triangle.splits();
            if splits != 0 {
                stack.extend(&triangle.children[..=splits]);
                continue;
            }
            if triangle.state == 0 || triangle.state > max_state {
                continue;
            }
            let state = usize::from(triangle.state);
            counts[state] += 1;
            for vertex in triangle.vertices {
                let point = self.vertices[vertex as usize];
                buckets[state].extend_from_slice(&point);
            }
        }
        let mut positions = Vec::with_capacity(buckets.iter().map(Vec::len).sum());
        for bucket in buckets {
            positions.extend(bucket);
        }
        (counts, positions)
    }
}

pub(crate) fn strict_facets(mesh: &ProjectMesh, state: u8) -> Result<SelectedFacets, SliceError> {
    strict_annotated_facets(mesh, &mesh.supported_facets, state)
}

pub(crate) fn strict_annotated_facets(
    mesh: &ProjectMesh,
    annotation: &super::FacetsAnnotation,
    state: u8,
) -> Result<SelectedFacets, SliceError> {
    Ok(Selector::deserialize(mesh, annotation)?.strict_facets(state))
}

pub(crate) fn ordinary_facets(
    mesh: &ProjectMesh,
    annotation: &super::FacetsAnnotation,
    state: u8,
) -> Result<SelectedFacets, SliceError> {
    Ok(Selector::deserialize(mesh, annotation)?.ordinary_facets(state))
}
