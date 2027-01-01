//! TriangleMeshSlicer.cpp::slice_mesh_slabs / make_slab_loops.

use std::{ops::Range, sync::LazyLock};

use super::{
    EndpointReference, FacetEdgeType, IntersectionLine, IntersectionPoint,
    chain_lines_by_triangle_connectivity, index_mesh_edges, topology::face_edge_ids_from_neighbors,
};
use crate::{
    CancelToken, SliceError,
    geometry::Polygon,
    parallel::{par_for_each_mut_try, par_map_try, par_range_map_try},
};

mod facet;

static NO_CANCEL: LazyLock<CancelToken> = LazyLock::new(CancelToken::new);

#[derive(Clone, Copy, PartialEq)]
enum Orientation {
    Up,
    Down,
    Vertical,
    Degenerate,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    General,
    Top,
    Bottom,
    TopBottom,
}

#[derive(Clone, Copy)]
struct SlabLine {
    line: IntersectionLine,
    kind: Kind,
}

trait SlabSink {
    fn push_at_slice(&mut self, slab: usize, entry: SlabLine);
    fn push_between(&mut self, slab: usize, line: IntersectionLine);
}

struct SlabLines {
    at_slice: Vec<Vec<SlabLine>>,
    between: Vec<Vec<IntersectionLine>>,
}

impl SlabSink for SlabLines {
    #[inline]
    fn push_at_slice(&mut self, slab: usize, entry: SlabLine) {
        self.at_slice[slab].push(entry);
    }

    #[inline]
    fn push_between(&mut self, slab: usize, line: IntersectionLine) {
        self.between[slab].push(line);
    }
}

#[derive(Default)]
struct SlabBatch {
    at_slice: Vec<(usize, SlabLine)>,
    between: Vec<(usize, IntersectionLine)>,
}

impl SlabSink for SlabBatch {
    #[inline]
    fn push_at_slice(&mut self, slab: usize, entry: SlabLine) {
        self.at_slice.push((slab, entry));
    }

    #[inline]
    fn push_between(&mut self, slab: usize, line: IntersectionLine) {
        self.between.push((slab, line));
    }
}

impl SlabBatch {
    fn replay_into(self, target: &mut SlabLines) {
        for (slab, entry) in self.at_slice {
            target.at_slice[slab].push(entry);
        }
        for (slab, line) in self.between {
            target.between[slab].push(line);
        }
    }
}

/// Ordinal of upstream `FacetEdgeType::Slab`, the type of every in-between slab line.
const SLAB_EDGE_TYPE: u8 = 5;

impl SlabLines {
    /// TriangleMeshSlicer.cpp:1077–1093: the facet loop leaves the lines in scheduling order.
    fn sort_canonically(&mut self) -> Result<(), SliceError> {
        par_for_each_mut_try(&mut self.at_slice, &NO_CANCEL, |_, slab| {
            slab.sort_unstable_by_key(|entry| entry.line.canonical_key(entry.kind as u8));
            Ok(())
        })?;
        par_for_each_mut_try(&mut self.between, &NO_CANCEL, |_, slab| {
            slab.sort_unstable_by_key(|line| line.canonical_key(SLAB_EDGE_TYPE));
            Ok(())
        })
    }
}

pub(crate) struct ProjectedSlabs {
    pub(crate) top: Vec<Vec<Polygon>>,
    pub(crate) bottom: Vec<Vec<Polygon>>,
    pub(crate) vertical: Vec<([f32; 3], [f32; 3])>,
}

pub(crate) struct BottomSlabs {
    pub(crate) polygons: Vec<Vec<Polygon>>,
    pub(crate) vertical: Vec<([f32; 3], [f32; 3])>,
}

fn point(vertex: [f32; 3], index: u32) -> IntersectionPoint {
    IntersectionPoint::new(
        crate::geometry::Point::new(vertex[0] as i64, vertex[1] as i64),
        EndpointReference::Vertex(index),
    )
}

fn line(a: IntersectionPoint, b: IntersectionPoint) -> IntersectionLine {
    IntersectionLine::new(a, b, FacetEdgeType::General)
}

fn reverse(input: IntersectionLine) -> IntersectionLine {
    line(input.b(), input.a())
}

fn top_reference(input: IntersectionPoint, edge_count: u32) -> IntersectionPoint {
    let reference = match input.reference() {
        EndpointReference::Vertex(index) => EndpointReference::Vertex(index),
        EndpointReference::Edge(index) => EndpointReference::Edge(index + edge_count),
    };
    IntersectionPoint::new(input.point(), reference)
}

fn vertical_facet(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let u: [f32; 3] = std::array::from_fn(|axis| b[axis] - a[axis]);
    let v: [f32; 3] = std::array::from_fn(|axis| c[axis] - a[axis]);
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let squared = normal[0] * normal[0] + (normal[1] * normal[1] + normal[2] * normal[2]);
    let normal = if squared > 0.0 {
        let length = squared.sqrt();
        normal.map(|value| value / length)
    } else {
        normal
    };
    (
        std::array::from_fn(|axis| (a[axis] + b[axis] + c[axis]) / 3.0),
        normal,
    )
}

fn supported_neighbors(
    neighbors: [Option<usize>; 3],
    orientations: &[Orientation],
    wanted: Orientation,
) -> [Option<usize>; 3] {
    neighbors.map(|neighbor| {
        neighbor.filter(|&index| {
            orientations[index] == wanted || orientations[index] == Orientation::Degenerate
        })
    })
}

pub(crate) fn slice_bottom_slabs(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    zs: &[f32],
    mirrored: bool,
) -> Result<BottomSlabs, SliceError> {
    let ProjectedSlabs {
        bottom, vertical, ..
    } = slice_mesh_slabs(vertices, triangles, zs, mirrored, (false, true, true))?;
    Ok(BottomSlabs {
        polygons: bottom,
        vertical,
    })
}

struct SlabFacetContext<'a> {
    vertices: &'a [[f32; 3]],
    triangles: &'a [[u32; 3]],
    zs: &'a [f32],
    face_neighbors: &'a [[Option<usize>; 3]],
    face_edges: &'a [[u32; 3]],
    orientations: &'a [Orientation],
    edge_count: u32,
}

impl SlabFacetContext<'_> {
    fn slice_range<S: SlabSink>(
        &self,
        faces: Range<usize>,
        mut top: Option<&mut S>,
        mut bottom: Option<&mut S>,
    ) {
        for face in faces {
            let triangle = self.triangles[face];
            let make_facet = |wanted| facet::Facet {
                vertices: triangle.map(|index| self.vertices[index as usize]),
                indices: triangle,
                neighbors: supported_neighbors(
                    self.face_neighbors[face],
                    self.orientations,
                    wanted,
                ),
                edges: self.face_edges[face],
            };
            if matches!(
                self.orientations[face],
                Orientation::Up | Orientation::Degenerate
            ) && let Some(lines) = top.as_deref_mut()
            {
                facet::slice::<true>(make_facet(Orientation::Up), self.edge_count, self.zs, lines);
            }
            if matches!(
                self.orientations[face],
                Orientation::Down | Orientation::Degenerate
            ) && let Some(lines) = bottom.as_deref_mut()
            {
                facet::slice::<false>(
                    make_facet(Orientation::Down),
                    self.edge_count,
                    self.zs,
                    lines,
                );
            }
        }
    }
}

pub(crate) fn slice_mesh_slabs(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    zs: &[f32],
    mirrored: bool,
    (want_top, want_bottom, include_vertical): (bool, bool, bool),
) -> Result<ProjectedSlabs, SliceError> {
    const FACES_PER_RANGE: usize = 2048;

    let face_neighbors = index_mesh_edges(triangles)?.build_face_neighbors();
    let (face_edges, edge_count) = face_edge_ids_from_neighbors(triangles, &face_neighbors)?;
    let mut orientations = Vec::with_capacity(triangles.len());
    let mut vertical = Vec::new();
    for triangle in triangles {
        let [a, b, c] = triangle.map(|index| vertices[index as usize]);
        let [ax, ay] = [a[0] as i64, a[1] as i64];
        let [bx, by] = [b[0] as i64, b[1] as i64];
        let [cx, cy] = [c[0] as i64, c[1] as i64];
        let determinant =
            ((bx - ax) * (cy - by) - (by - ay) * (cx - bx)) * if mirrored { -1 } else { 1 };
        let orientation = if determinant > 0 {
            Orientation::Up
        } else if determinant < 0 {
            Orientation::Down
        } else if a == b || a == c || b == c {
            Orientation::Degenerate
        } else {
            Orientation::Vertical
        };
        if orientation == Orientation::Vertical && include_vertical {
            vertical.push(vertical_facet(a, b, c));
        }
        orientations.push(orientation);
    }
    let new_lines = || SlabLines {
        at_slice: vec![Vec::new(); zs.len()],
        between: vec![Vec::new(); zs.len()],
    };
    let (mut top, mut bottom) = (want_top.then(new_lines), want_bottom.then(new_lines));
    let ctx = SlabFacetContext {
        vertices,
        triangles,
        zs,
        face_neighbors: &face_neighbors,
        face_edges: &face_edges,
        orientations: &orientations,
        edge_count,
    };
    let ranges = triangles.len().div_ceil(FACES_PER_RANGE);
    if cfg!(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    )) && ranges > 1
    {
        let batches = par_range_map_try(ranges, &NO_CANCEL, |range| {
            let first = range * FACES_PER_RANGE;
            let end = (first + FACES_PER_RANGE).min(triangles.len());
            let mut top_batch = want_top.then(SlabBatch::default);
            let mut bottom_batch = want_bottom.then(SlabBatch::default);
            ctx.slice_range(first..end, top_batch.as_mut(), bottom_batch.as_mut());
            Ok((top_batch, bottom_batch))
        })?;
        // Replay batches in deterministic facet order before canonical sort.
        for (top_batch, bottom_batch) in batches {
            if let (Some(batch), Some(lines)) = (top_batch, top.as_mut()) {
                batch.replay_into(lines);
            }
            if let (Some(batch), Some(lines)) = (bottom_batch, bottom.as_mut()) {
                batch.replay_into(lines);
            }
        }
    } else {
        ctx.slice_range(0..triangles.len(), top.as_mut(), bottom.as_mut());
    }
    for lines in [top.as_mut(), bottom.as_mut()].into_iter().flatten() {
        lines.sort_canonically()?;
    }
    Ok(ProjectedSlabs {
        top: top
            .map(|lines| make_loops::<true>(lines, edge_count))
            .transpose()?
            .unwrap_or_default(),
        bottom: bottom
            .map(|lines| make_loops::<false>(lines, edge_count))
            .transpose()?
            .unwrap_or_default(),
        vertical,
    })
}

fn make_loops<const TOP: bool>(
    lines: SlabLines,
    edge_count: u32,
) -> Result<Vec<Vec<Polygon>>, SliceError> {
    let SlabLines { at_slice, between } = lines;
    let count = at_slice.len();
    let indexed: Vec<(usize, Vec<IntersectionLine>)> = between.into_iter().enumerate().collect();
    par_map_try(indexed, &NO_CANCEL, |(slab, mut between_slab)| {
        let mut input = Vec::new();
        let below = if TOP { Some(slab) } else { slab.checked_sub(1) };
        let above = if !TOP || slab + 1 < count {
            Some(slab + usize::from(TOP))
        } else {
            None
        };
        if let Some(index) = below {
            input.extend(
                at_slice[index]
                    .iter()
                    .filter(|entry| entry.kind != Kind::Top)
                    .map(|entry| entry.line),
            );
        }
        input.append(&mut between_slab);
        if let Some(index) = above {
            input.extend(
                at_slice[index]
                    .iter()
                    .filter(|entry| entry.kind != Kind::Bottom)
                    .map(|entry| {
                        let reversed = reverse(entry.line);
                        line(
                            top_reference(reversed.a(), edge_count),
                            top_reference(reversed.b(), edge_count),
                        )
                    }),
            );
        }
        let (loops, open) = chain_lines_by_triangle_connectivity(input, &[]).into_parts();
        debug_assert!(open.is_empty(), "slab facet connectivity must close");
        Ok(loops)
    })
}
