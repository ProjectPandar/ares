//! 3D Delaunay hole-patch search (`Triangulate_hole_polyline.h` DT branch).
mod big;
mod delaunay;
mod delaunay2;
mod delaunay3;
mod det;
mod graph;
mod predicates;
mod search;
mod spatial;

use super::{Face, Failure, SliceError, Vertex, cubic, quad};

pub(super) fn hole_patch(
    vertices: &[Vertex],
    faces: &[Face],
    ring: &[usize],
) -> Result<Option<Vec<Face>>, Failure> {
    let n = ring.len();
    let points: Vec<[f64; 3]> = ring.iter().map(|&v| vertices[v].map(f64::from)).collect();
    let Some(delaunay) = delaunay::build(&points) else {
        return Ok(None);
    };
    let base = graph::edge_map(&delaunay.faces, n);
    let mut edge_exist = vec![false; n];
    let mut complete = true;
    for (i, slot) in edge_exist.iter_mut().enumerate() {
        let j = (i + 1) % n;
        let key = if i < j {
            (i as u32, j as u32)
        } else {
            (j as u32, i as u32)
        };
        if base.contains_key(&key) {
            *slot = true;
        } else {
            complete = false;
        }
    }
    let candidate_map = if complete {
        base
    } else {
        graph::extra_graph(&base, &edge_exist, n)
    };
    let existing = quad::existing_edges(faces, ring);
    let Some(q) = cubic::opposite_points(vertices, faces, ring) else {
        return Ok(None);
    };
    match search::search(&points, Some(&q), &existing, &candidate_map, n) {
        search::SearchResult::OrderDependent => Err(SliceError::StlRepairOrderDependentHole.into()),
        search::SearchResult::NoPatch => Ok(None),
        search::SearchResult::Patch(lambda) => Ok(graph::trace(ring, &lambda)),
    }
}
