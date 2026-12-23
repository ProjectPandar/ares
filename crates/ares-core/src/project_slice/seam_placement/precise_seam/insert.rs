//! Strong seam insertion (`PreciseSeam.cpp:570-752`): insert the chosen
//! strong target point (and its refine neighbours) into the candidate
//! polygon, in scaled integer coordinates.

use crate::{SliceError, geometry::Point};

use super::{
    PreciseSeamWarnings, PreparedPerimeter, StrongModifier, StrongSeamTarget, TOLERANCE_LINEAR,
    TOLERANCE_SQUARED, extract::extract_perimeter_segments,
};

fn squared_distance(a: Point, b: Point) -> i64 {
    let dx = a.x() - b.x();
    let dy = a.y() - b.y();
    dx * dx + dy * dy
}

/// Inserts a point on edge `edge_start_idx`, or reuses a vertex closer than
/// TOLERANCE_LINEAR. Returns `{final coordinates, index}`. Requires at
/// least three vertices (`PreciseSeam.cpp:570-614`).
pub(super) fn insert_point_into_perimeter(
    point: Point,
    edge_start_idx: usize,
    perimeter: &mut Vec<Point>,
) -> (Point, usize) {
    debug_assert!(perimeter.len() >= 3);
    let perim_max = perimeter.len();
    let vtx_end = (edge_start_idx + 1) % perim_max;
    let perim_p_start = perimeter[edge_start_idx];
    let perim_p_end = perimeter[vtx_end];

    // Check proximity to edge vertices.
    if squared_distance(point, perim_p_start) < TOLERANCE_SQUARED {
        return (perim_p_start, edge_start_idx);
    }
    if squared_distance(point, perim_p_end) < TOLERANCE_SQUARED {
        return (perim_p_end, vtx_end);
    }

    // On the closing edge, append instead of inserting at index 0: callers
    // insert in descending source order and rely on earlier indices staying
    // valid.
    let insert_pos = if edge_start_idx == perim_max - 1 {
        perimeter.push(point);
        perimeter.len() - 1
    } else {
        perimeter.insert(vtx_end, point);
        vtx_end
    };
    (perimeter[insert_pos], insert_pos)
}

/// Adds a helper point TOLERANCE_LINEAR after (+1) or before (-1) vertex
/// `point_idx`; skips edges shorter than 2 * TOLERANCE_LINEAR
/// (`PreciseSeam.cpp:618-674`).
pub(super) fn refine_at_vertex(point_idx: usize, direction: i32, perimeter: &mut Vec<Point>) {
    debug_assert!(perimeter.len() >= 3);
    debug_assert!(direction == 1 || direction == -1);
    let perim_max = perimeter.len();
    let (edge_start_idx, edge_end_idx) = if direction == 1 {
        (point_idx, (point_idx + 1) % perim_max)
    } else {
        ((point_idx + perim_max - 1) % perim_max, point_idx)
    };
    let edge_start = perimeter[edge_start_idx];
    let edge_end = perimeter[edge_end_idx];
    let edge_vector = [
        (edge_end.x() - edge_start.x()) as f64,
        (edge_end.y() - edge_start.y()) as f64,
    ];
    let edge_length = edge_vector[0].hypot(edge_vector[1]);

    // The helper needs TOLERANCE_LINEAR of edge on both sides.
    if edge_length < 2.0 * TOLERANCE_LINEAR as f64 {
        return;
    }
    let unit = [edge_vector[0] / edge_length, edge_vector[1] / edge_length];
    let offset = [
        (TOLERANCE_LINEAR as f64 * unit[0]) as i64,
        (TOLERANCE_LINEAR as f64 * unit[1]) as i64,
    ];
    let new_point = if direction == 1 {
        Point::new(edge_start.x() + offset[0], edge_start.y() + offset[1])
    } else {
        Point::new(edge_end.x() - offset[0], edge_end.y() - offset[1])
    };
    // On the closing edge, append instead of inserting at index 0.
    if edge_start_idx == perim_max - 1 {
        perimeter.push(new_point);
    } else {
        perimeter.insert(edge_end_idx, new_point);
    }
}

/// Inserts the seam point of the first strong modifier with a usable
/// segment on this perimeter and returns it, or `None`
/// (`PreciseSeam.cpp:695-752`). `perimeter` is the mutable candidate
/// polygon (no closing repeat); `prepared` must describe it before any change.
pub(in crate::project_slice) fn insert_strong_seam_point(
    strong: &[StrongModifier],
    perimeter: &mut Vec<Point>,
    prepared: &PreparedPerimeter,
    layer_id: usize,
    warnings: &PreciseSeamWarnings,
) -> Result<Option<Point>, SliceError> {
    if strong.is_empty() || !prepared.valid {
        return Ok(None);
    }
    for modifier in strong {
        let mode = modifier.mode;
        let Some(regions) = modifier.layers.get(layer_id) else {
            continue;
        };
        let extracted = extract_perimeter_segments(prepared, regions, mode)?;
        warnings.record_extraction(modifier.key, mode, &extracted);
        // Full containment leaves no intersection to place the point on.
        if extracted.full_containment {
            warnings.mark_full_containment(mode);
            continue;
        }
        if extracted.segments.is_empty() {
            continue;
        }
        if extracted.segments.len() > 1 {
            warnings.mark_multiple_intersections(mode);
        }
        // Lengths are compared exactly: for a symmetric modifier the chosen
        // face may alternate between layers, which is accepted. Slice
        // coordinates already include object rotation and retain bed axes:
        // farther (+Y), then left (-X) breaks ties.
        let mut target = StrongSeamTarget {
            point: Point::new(0, 0),
            edge_index: 0,
        };
        let mut longest = -1.0_f64;
        for segment in &extracted.segments {
            let candidate = segment.strong_target.expect("strong segment target");
            let farther_or_left = candidate.point.y() > target.point.y()
                || (candidate.point.y() == target.point.y()
                    && candidate.point.x() < target.point.x());
            if segment.length > longest || (segment.length == longest && farther_or_left) {
                longest = segment.length;
                target = candidate;
            }
        }
        let (seam_point, seam_index) =
            insert_point_into_perimeter(target.point, target.edge_index, perimeter);
        // Preserve the insertion order: refining before first would shift
        // the seam index.
        refine_at_vertex(seam_index, 1, perimeter);
        refine_at_vertex(seam_index, -1, perimeter);
        return Ok(Some(seam_point));
    }
    Ok(None)
}
