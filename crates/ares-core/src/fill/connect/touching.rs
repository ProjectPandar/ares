// Ports the active occupied-boundary visitor in OrcaSlicer FillBase.cpp:995-1241.

use super::collision::{
    EuclideanInterval, ExpandedInfillBounds, F64Segment, clipped_infill_segments,
    collision_interval_with_bounds, thick_trace_lines,
};
use super::contour::closed_contour_distance_ccw;
use super::scale::{coord_from_completed, inflate_bbox_round_delta, scaled_epsilon, scaled_f64};
use super::types::{BoundaryContour, Intersection};
use crate::geometry::{BoundingBox, ClipperError, CoordinateScale, EdgeGrid, GridEdge, Point};

#[expect(
    clippy::too_many_arguments,
    clippy::excessive_nesting,
    reason = "the source visitor preserves path, segment, trace, cell, and edge traversal order"
)]
pub(super) fn mark_boundary_segments_touching_infill(
    boundary: &[BoundaryContour],
    intersections: &mut [Intersection],
    contour_intersections: &[Vec<usize>],
    boundary_bbox: BoundingBox,
    paths: &[Option<Vec<Point>>],
    clip_distance: f64,
    distance_colliding: f64,
    scale: CoordinateScale,
) -> Result<(), ClipperError> {
    debug_assert_eq!(boundary.len(), contour_intersections.len());
    debug_assert!(
        boundary
            .iter()
            .all(|contour| contour.points.len() + 1 == contour.params.len())
    );

    let grid = touching_grid(
        boundary,
        boundary_bbox,
        clip_distance,
        distance_colliding,
        scale,
    )?;
    let epsilon = scaled_epsilon(scale);
    let box_pad = (distance_colliding * 1.45) as i64 + 16;

    let process_slice =
        |slice: &[Option<Vec<Point>>], target: &mut [Intersection]| -> Result<(), ClipperError> {
            for points in slice.iter().flatten() {
                for infill in clipped_infill_segments(points, clip_distance) {
                    let min_p = Point::new(
                        (infill.a.x.min(infill.b.x) as i64).saturating_sub(box_pad),
                        (infill.a.y.min(infill.b.y) as i64).saturating_sub(box_pad),
                    );
                    let max_p = Point::new(
                        (infill.a.x.max(infill.b.x) as i64).saturating_add(box_pad),
                        (infill.a.y.max(infill.b.y) as i64).saturating_add(box_pad),
                    );
                    let mut has_edges = false;
                    grid.visit_cells_intersecting_box(min_p, max_p, |_, _, edges| {
                        if !edges.is_empty() {
                            has_edges = true;
                            return false;
                        }
                        true
                    });
                    if !has_edges {
                        // Still run range check only if near i64 extremes; inside grid bounds it always fits.
                        if grid_contains(&grid, min_p) && grid_contains(&grid, max_p) {
                            continue;
                        }
                    }
                    let bounds = ExpandedInfillBounds::new(infill, distance_colliding + epsilon);
                    for (trace_start, trace_end) in thick_trace_lines(infill, distance_colliding)? {
                        debug_assert!(grid_contains(&grid, trace_start));
                        debug_assert!(grid_contains(&grid, trace_end));
                        grid.visit_cells_intersecting_line(
                            trace_start,
                            trace_end,
                            |_, _, cell_edges| {
                                for &edge in cell_edges {
                                    mark_edge_overlap(
                                        &grid,
                                        edge,
                                        (infill, bounds),
                                        distance_colliding,
                                        epsilon,
                                        boundary,
                                        target,
                                        contour_intersections,
                                    );
                                }
                                true
                            },
                        )?;
                    }
                }
            }
            Ok(())
        };

    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    {
        let total_points: usize = paths.iter().flatten().map(Vec::len).sum();
        if total_points >= 8_192 && paths.len() >= 16 {
            use rayon::prelude::*;
            let chunk_size = (paths.len() / 32).max(16);
            let partials: Vec<Result<Vec<Intersection>, ClipperError>> = paths
                .par_chunks(chunk_size)
                .map(|chunk| {
                    let mut local = intersections.to_vec();
                    process_slice(chunk, &mut local)?;
                    Ok(local)
                })
                .collect();
            for partial in partials {
                merge_intersections(intersections, &partial?);
            }
            return Ok(());
        }
    }

    process_slice(paths, intersections)
}

#[cfg(all(
    feature = "parallel",
    any(not(target_arch = "wasm32"), feature = "wasm-threads")
))]
fn merge_intersections(dst: &mut [Intersection], src: &[Intersection]) {
    for (d, s) in dst.iter_mut().zip(src) {
        if s.consumed {
            d.consumed = true;
        }
        if s.prev_trimmed {
            d.prev_trimmed = true;
        }
        if s.not_taken_prev < d.not_taken_prev {
            d.not_taken_prev = s.not_taken_prev;
        }
        if s.next_trimmed {
            d.next_trimmed = true;
        }
        if s.not_taken_next < d.not_taken_next {
            d.not_taken_next = s.not_taken_next;
        }
    }
}

fn grid_contains(grid: &EdgeGrid, point: Point) -> bool {
    let (min, max) = grid.bounds();
    point.x() >= min.x() && point.x() <= max.x() && point.y() >= min.y() && point.y() <= max.y()
}

fn touching_grid(
    boundary: &[BoundaryContour],
    boundary_bbox: BoundingBox,
    clip_distance: f64,
    distance_colliding: f64,
    scale: CoordinateScale,
) -> Result<EdgeGrid, ClipperError> {
    let bounds = inflate_bbox_round_delta(boundary_bbox, distance_colliding * 1.43)?;
    let resolution =
        coord_from_completed(clip_distance.max(distance_colliding) + scaled_f64(10.0, scale))?;
    EdgeGrid::new_from_contours(
        boundary.iter().map(|contour| contour.points.as_slice()),
        bounds.min,
        bounds.max,
        resolution,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the source collision visitor keeps grid, geometry, and mutable interval state explicit"
)]
fn mark_edge_overlap(
    grid: &EdgeGrid,
    edge: GridEdge,
    (infill, bounds): (F64Segment, ExpandedInfillBounds),
    radius: f64,
    epsilon: f64,
    boundary: &[BoundaryContour],
    intersections: &mut [Intersection],
    contour_intersections: &[Vec<usize>],
) {
    let ordered = &contour_intersections[edge.contour_index];
    if ordered.is_empty() {
        return;
    }

    let (start, end) = grid.segment(edge);
    let Some(interval) = collision_interval_with_bounds(
        F64Segment::from_points(start, end),
        infill,
        bounds,
        radius,
        epsilon,
    ) else {
        return;
    };
    mark_interval(
        &boundary[edge.contour_index],
        edge.segment_index,
        interval,
        intersections,
        ordered,
    );
}

fn mark_interval(
    contour: &BoundaryContour,
    segment_index: usize,
    interval: EuclideanInterval,
    intersections: &mut [Intersection],
    ordered: &[usize],
) {
    debug_assert!(interval.start >= 0.0);
    debug_assert!(interval.end >= 0.0);
    debug_assert!(interval.start <= interval.end);

    let segment_start = contour.params[segment_index];
    let segment_end = contour.params[segment_index + 1];
    let overlap_start = cpp_min(segment_end, segment_start + interval.start);
    let overlap_end = cpp_min(segment_end, segment_start + interval.end);
    let contour_length = *contour
        .params
        .last()
        .expect("a parameterized boundary must contain its total length");

    let (low, high) = intersection_span(intersections, ordered, overlap_start, overlap_end);
    consume_interior(intersections, low, high);

    let low_trim =
        closed_contour_distance_ccw(intersections[low].param, overlap_start, contour_length);
    intersections[low].trim_next(low_trim);
    let high_trim =
        closed_contour_distance_ccw(overlap_end, intersections[high].param, contour_length);
    intersections[high].trim_prev(high_trim);
    debug_assert_eq!(
        intersections[low].next_trimmed,
        intersections[high].prev_trimmed
    );
}

fn intersection_span(
    intersections: &[Intersection],
    ordered: &[usize],
    overlap_start: f64,
    overlap_end: f64,
) -> (usize, usize) {
    if ordered.len() == 1 {
        return (ordered[0], ordered[0]);
    }

    let mut low = lower_bound_wrapping(intersections, ordered, overlap_start);
    let high = lower_bound_wrapping(intersections, ordered, overlap_end);
    if intersections[low].param != overlap_start {
        low = intersections[low]
            .prev
            .expect("connected boundary intersections must be linked");
    }
    debug_assert_ne!(low, high);
    (low, high)
}

fn lower_bound_wrapping(
    intersections: &[Intersection],
    ordered: &[usize],
    parameter: f64,
) -> usize {
    let position = ordered.partition_point(|&index| intersections[index].param < parameter);
    ordered.get(position).copied().unwrap_or(ordered[0])
}

fn consume_interior(intersections: &mut [Intersection], low: usize, high: usize) {
    let mut current = intersections[low]
        .next
        .expect("connected boundary intersections must be linked");
    while current != high {
        let next = intersections[current]
            .next
            .expect("connected boundary intersections must be linked");
        intersections[current].consume_prev();
        intersections[current].consume_next();
        current = next;
    }
}

fn cpp_min(left: f64, right: f64) -> f64 {
    if right < left { right } else { left }
}
