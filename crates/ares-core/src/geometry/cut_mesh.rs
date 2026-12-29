//! `TriangleMeshSlicer.cpp::cut_mesh` and `slice_facet_for_cut_mesh`.

use crate::SliceError;
use crate::mesh_slicer::{
    EndpointReference, FacetEdgeType, IntersectionLine, IntersectionPoint, index_mesh_edges,
};

use super::{CoordinateScale, Point};

mod caps;

const SCALE: CoordinateScale = CoordinateScale::Normal;

#[derive(Default)]
pub(crate) struct CutMesh {
    pub(crate) vertices: Vec<[f32; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

#[derive(Default)]
struct Half {
    triangles: Vec<[u32; 3]>,
    lines: Vec<IntersectionLine>,
}

struct Facet {
    ids: [u32; 3],
    edges: [u32; 3],
    points: [[f32; 3]; 3],
}

/// Upper then lower, with each half's cap facets appended last.
pub(crate) fn cut_mesh(
    mut vertices: Vec<[f32; 3]>,
    triangles: &[[u32; 3]],
    z: f32,
) -> Result<[CutMesh; 2], SliceError> {
    let topology = index_mesh_edges(triangles)?;
    let mut edge_vertices = vec![None; topology.edge_count() as usize];
    let original_count = vertices.len();
    let mut halves = [Half::default(), Half::default()];
    for (&ids, &edges) in triangles.iter().zip(topology.face_edge_ids()) {
        let facet = Facet {
            ids,
            edges,
            points: ids.map(|id| vertices[id as usize]),
        };
        facet.cut(z, &mut halves, &mut vertices, &mut edge_vertices);
    }
    let [upper, lower] = halves;
    Ok([
        caps::finish(upper, &vertices, original_count, z, true),
        caps::finish(lower, &vertices, original_count, z, false),
    ])
}

impl Facet {
    fn cut(
        &self,
        z: f32,
        halves: &mut [Half; 2],
        vertices: &mut Vec<[f32; 3]>,
        edge_vertices: &mut [Option<u32>],
    ) {
        let heights = self.points.map(|point| point[2]);
        let min = heights.into_iter().reduce(f32::min).unwrap();
        let max = heights.into_iter().reduce(f32::max).unwrap();
        let on_plane = heights.map(|h| equal(h, z));
        let above = heights.map(|h| h > z);
        let keep = if min > z || (equal(min, z) && max > z) {
            Some(0)
        } else if max < z || (equal(max, z) && min < z) {
            Some(1)
        } else {
            None
        };
        if let Some(side) = keep {
            halves[side].triangles.push(self.ids);
        }
        if f64::from(z) <= f64::from(min) - 1e-4 || f64::from(z) >= f64::from(max) + 1e-4 {
            return;
        }
        let on_plane_count = on_plane.into_iter().filter(|on| *on).count();
        if on_plane_count == 2 && !equal(min, max) {
            self.boundary_edge(on_plane, above, halves);
        } else if on_plane_count < 2 && min < z && max > z {
            let lowest = [1, 2, 0]
                .into_iter()
                .find(|&i| equal(heights[i], min))
                .unwrap();
            let Some((line, hits)) = self.section(z, lowest, (on_plane, above)) else {
                return;
            };
            halves[0].lines.push(line);
            halves[1].lines.push(line);
            if keep.is_none() {
                self.split(
                    (on_plane, above),
                    hits,
                    (z, vertices, edge_vertices),
                    halves,
                );
            }
        }
    }

    fn boundary_edge(&self, on_plane: [bool; 3], above: [bool; 3], halves: &mut [Half; 2]) {
        let i = (0..3)
            .find(|&i| on_plane[i] && on_plane[(i + 1) % 3])
            .unwrap();
        let j = (i + 1) % 3;
        let lower = !above[(i + 2) % 3];
        let [a, b] = if lower { [j, i] } else { [i, j] };
        halves[usize::from(lower)].lines.push(IntersectionLine::new(
            inherited(self.points[a], self.ids[a]),
            inherited(self.points[b], self.ids[b]),
            FacetEdgeType::Top,
        ));
    }

    fn section(
        &self,
        z: f32,
        lowest: usize,
        (on_plane, above): ([bool; 3], [bool; 3]),
    ) -> Option<(IntersectionLine, [Option<IntersectionPoint>; 3])> {
        let mut hits = [None; 3];
        let mut chord = [None; 2];
        let mut count = 0;
        for offset in 0..3 {
            let i = (lowest + offset) % 3;
            let j = (i + 1) % 3;
            let hit = if let Some(at) = [i, j].into_iter().find(|&at| on_plane[at]) {
                inherited(self.points[at], self.ids[at])
            } else if above[i] != above[j] {
                crossing(
                    [self.points[i], self.points[j]],
                    [self.ids[i], self.ids[j]],
                    self.edges[i],
                    z,
                )
            } else {
                continue;
            };
            hits[i] = Some(hit);
            if !chord.contains(&Some(hit)) {
                chord[count] = Some(hit);
                count += 1;
            }
        }
        // A near-coplanar facet can touch the plane at just one vertex.
        let [Some(a), Some(b)] = chord else {
            return None;
        };
        Some((IntersectionLine::new(b, a, FacetEdgeType::General), hits))
    }

    fn split(
        &self,
        (on_plane, above): ([bool; 3], [bool; 3]),
        hits: [Option<IntersectionPoint>; 3],
        (z, vertices, edge_vertices): (f32, &mut Vec<[f32; 3]>, &mut [Option<u32>]),
        halves: &mut [Half; 2],
    ) {
        let isolated = if on_plane.contains(&true) {
            (0..3).find(|&i| !on_plane[i] && above[i]).unwrap()
        } else {
            (0..3)
                .find(|&i| above[(i + 1) % 3] == above[(i + 2) % 3])
                .unwrap()
        };
        let next = (isolated + 1) % 3;
        let prev = (isolated + 2) % 3;
        let [a, b] =
            [isolated, prev].map(|i| self.cut_vertex(hits[i].unwrap(), z, vertices, edge_vertices));
        let [v0, v1, v2] = [self.ids[isolated], self.ids[next], self.ids[prev]];
        let side = usize::from(!above[isolated]);
        push_triangle(&mut halves[side].triangles, [v0, a, b]);
        let other = &mut halves[1 - side].triangles;
        if a == v1 {
            push_triangle(other, [v1, v2, b]);
        } else {
            push_triangle(other, [v1, v2, a]);
            push_triangle(other, [v2, b, a]);
        }
    }

    fn cut_vertex(
        &self,
        hit: IntersectionPoint,
        z: f32,
        vertices: &mut Vec<[f32; 3]>,
        edge_vertices: &mut [Option<u32>],
    ) -> u32 {
        let edge = match hit.reference() {
            EndpointReference::Vertex(id) => return id,
            EndpointReference::Edge(edge) => edge,
        };
        let point = unscale(hit.point(), z);
        if let Some(index) = self
            .points
            .iter()
            .position(|vertex| vertex.iter().zip(point).all(|(&a, b)| equal(a, b)))
        {
            return self.ids[index];
        }
        edge_vertex(&mut edge_vertices[edge as usize], vertices, point)
    }
}

fn equal(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-3
}

fn scaled(p: f32) -> f32 {
    SCALE.scaled_delta(f64::from(p)) as f32
}

fn inherited(vertex: [f32; 3], id: u32) -> IntersectionPoint {
    IntersectionPoint::new(
        Point::new(scaled(vertex[0]) as i64, scaled(vertex[1]) as i64),
        EndpointReference::Vertex(id),
    )
}

fn crossing([a, b]: [[f32; 3]; 2], [i, j]: [u32; 2], edge: u32, z: f32) -> IntersectionPoint {
    let (a, b) = if i < j { (a, b) } else { (b, a) };
    let t = (f64::from(z) - f64::from(b[2])) / (f64::from(a[2]) - f64::from(b[2]));
    let coord = |axis| {
        let (x, y) = (f64::from(scaled(a[axis])), f64::from(scaled(b[axis])));
        (y + (x - y) * t + 0.5).floor() as i64
    };
    IntersectionPoint::new(
        Point::new(coord(0), coord(1)),
        EndpointReference::Edge(edge),
    )
}

fn unscale(point: Point, z: f32) -> [f32; 3] {
    [
        SCALE.unscale(point.x()) as f32,
        SCALE.unscale(point.y()) as f32,
        z,
    ]
}

fn push_triangle(triangles: &mut Vec<[u32; 3]>, [a, b, c]: [u32; 3]) {
    if a != b && a != c && b != c {
        triangles.push([a, b, c]);
    }
}

fn edge_vertex(existing: &mut Option<u32>, vertices: &mut Vec<[f32; 3]>, point: [f32; 3]) -> u32 {
    *existing.get_or_insert_with(|| {
        let id = vertices.len() as u32;
        vertices.push(point);
        id
    })
}

mod plane;
pub use plane::{cut_closed_mesh_with_plane, section_plane_distance};
