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

type LambdaMap = std::collections::HashMap<(u32, u32), u32>;

// `Compact_container` blocks grow 14, 30, 46, ... cells. The first block
// whose allocation exceeds glibc's initial 128 KiB mmap threshold is block
// 114, starting at cell index 104,652; later block addresses are not
// ascending. `cells` is the peak number of live cells plus the new star
// before conflict cells are freed, matching CGAL's allocation peak.
const ASCENDING_CELL_LIMIT: usize = 104_652;

pub(super) fn hole_patch(
    vertices: &[Vertex],
    faces: &[Face],
    ring: &[usize],
) -> Result<Option<Vec<Face>>, Failure> {
    let points: Vec<[f64; 3]> = ring.iter().map(|&v| vertices[v].map(f64::from)).collect();
    let existing = quad::existing_edges(faces, ring);
    let Some(q) = cubic::opposite_points(vertices, faces, ring) else {
        return Ok(None);
    };
    let Some(lambda) = search_lambda(&points, Some(&q), &existing)? else {
        return Ok(None);
    };
    Ok(graph::trace(ring, &lambda))
}

/// `Triangulate_hole_polyline` DT3 search over explicit points and third
/// points, traced in polyline order.
pub(in super::super) fn polyline_patch(
    points: &[[f64; 3]],
    third_points: &[[f64; 3]],
    existing: &[(usize, usize)],
) -> Result<Option<Vec<[usize; 3]>>, Failure> {
    let Some(lambda) = search_lambda(points, Some(third_points), existing)? else {
        return Ok(None);
    };
    Ok(graph::trace_polyline(points.len(), &lambda))
}

fn search_lambda(
    points: &[[f64; 3]],
    q: Option<&[[f64; 3]]>,
    existing: &[(usize, usize)],
) -> Result<Option<LambdaMap>, Failure> {
    let n = points.len();
    let Some(delaunay) = delaunay::build(points) else {
        return Ok(None);
    };
    if delaunay.cells > ASCENDING_CELL_LIMIT {
        return Err(SliceError::StlRepairOrderDependentHole.into());
    }
    let base = graph::edge_map(&delaunay.faces, n);
    let mut missing = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let key = if i < j {
            (i as u32, j as u32)
        } else {
            (j as u32, i as u32)
        };
        if !base.contains_key(&key) {
            missing.push((i, j));
        }
    }
    let candidate_map = graph::CandidateSpace::new(base, missing.into_iter(), n);
    match search::search(points, q, existing, &candidate_map, n) {
        search::SearchResult::OrderDependent => Err(SliceError::StlRepairOrderDependentHole.into()),
        search::SearchResult::NoPatch => Ok(None),
        search::SearchResult::Patch(lambda) => Ok(Some(lambda)),
    }
}
