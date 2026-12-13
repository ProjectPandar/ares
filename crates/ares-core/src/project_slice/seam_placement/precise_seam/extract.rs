//! Segment extraction (`PreciseSeam.cpp:369-533`): clip a prepared
//! perimeter against a modifier's regions and assemble the bound segments.

use crate::{
    SliceError,
    geometry::{ClipperError, Point, intersection_open_polylines},
    project::PreciseSeamType,
};

use super::{
    ModifierRegions, PerimeterPosition, PerimeterSegment, PreparedPerimeter, SegmentExtraction,
    StrongSeamTarget, TOLERANCE_LINEAR, bind::ClippedEdgeInterval, bind::append_fragment,
};

/// Finalize one joined strong segment; only Center needs temporary
/// per-edge lengths (`PreciseSeam.cpp:369-406`).
fn prepare_strong_segment(
    segment: &mut PerimeterSegment,
    mode: PreciseSeamType,
    compare_lengths: bool,
) {
    let center = mode == PreciseSeamType::Center;
    let mut edge_lengths = Vec::new();
    // A single Left/Right segment needs only its endpoint; Center always
    // needs arc length.
    if center || compare_lengths {
        for i in 0..segment.edge_indices.len() {
            let a = segment.points[i];
            let b = segment.points[i + 1];
            let length = ((b.x() - a.x()) as f64).hypot((b.y() - a.y()) as f64);
            segment.length += length;
            if center {
                edge_lengths.push(length);
            }
        }
    }
    if mode == PreciseSeamType::Left {
        segment.strong_target = Some(StrongSeamTarget {
            point: segment.points[0],
            edge_index: segment.begin.edge_index,
        });
        return;
    }
    segment.strong_target = Some(StrongSeamTarget {
        point: *segment.points.last().expect("segment points"),
        edge_index: segment.end.edge_index,
    });
    if !center {
        return;
    }
    // The total is now known; reuse local lengths to locate its half
    // without new square roots.
    let mut remaining = segment.length * 0.5;
    for (i, &length) in edge_lengths.iter().enumerate() {
        if remaining <= length && length > 0.0 {
            let a = segment.points[i];
            let b = segment.points[i + 1];
            segment.strong_target = Some(StrongSeamTarget {
                point: Point::new(
                    a.x() + ((remaining / length) * (b.x() - a.x()) as f64) as i64,
                    a.y() + ((remaining / length) * (b.y() - a.y()) as f64) as i64,
                ),
                edge_index: segment.edge_indices[i],
            });
            return;
        }
        remaining -= length;
    }
}

fn is_strong(mode: PreciseSeamType) -> bool {
    matches!(
        mode,
        PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right
    )
}

/// Clips a prepared, unchanged perimeter (>= 3 vertices, no consecutive
/// duplicates, either direction) against a modifier's regions and returns
/// its segments; strong targets are prepared only where needed
/// (`PreciseSeam.cpp:408-533`).
pub(super) fn extract_perimeter_segments(
    prepared: &PreparedPerimeter,
    modifier: &ModifierRegions,
    mode: PreciseSeamType,
) -> Result<SegmentExtraction, SliceError> {
    let mut result = SegmentExtraction::default();
    if !prepared.valid {
        result.valid = false;
        return Ok(result);
    }
    let perimeter: &[Point] = &prepared.points;
    let count = perimeter.len();
    let mut intervals: Vec<ClippedEdgeInterval> = Vec::new();
    // Clip only accepted regions, with their holes still attached to the
    // exterior; clip as an open line, without offsets or contact rules.
    for region in modifier {
        if region.polygon.contour().points().is_empty() || !prepared.bounds.overlap(region.bounds) {
            continue;
        }
        let mut clip: Vec<crate::geometry::Polygon> = vec![region.polygon.contour().clone()];
        clip.extend(region.polygon.holes().iter().cloned());
        let clipped = intersection_open_polylines(std::slice::from_ref(&prepared.line), &clip)
            .map_err(map_clipper_error)?;
        for fragment in clipped {
            let fragment_points = fragment.points();
            // Clipper returns a single point where a border only touches
            // the line: nothing to bind.
            if fragment_points.len() >= 2
                && !append_fragment(fragment_points, perimeter, &mut intervals)
            {
                result.discarded_fragments += 1;
            }
        }
    }

    intervals.sort_by(|a, b| {
        a.edge
            .cmp(&b.edge)
            .then_with(|| a.begin.total_cmp(&b.begin))
            .then_with(|| a.end.total_cmp(&b.end))
    });
    // Union overlaps on the same occurrence of an edge, never across equal
    // coordinates.
    let mut merged: Vec<ClippedEdgeInterval> = Vec::new();
    for interval in intervals {
        match merged.last_mut() {
            Some(last)
                if last.edge == interval.edge
                    && (interval.begin <= last.end || interval.first == last.last) =>
            {
                if interval.end > last.end {
                    last.end = interval.end;
                    last.last = interval.last;
                }
            }
            _ => merged.push(interval),
        }
    }
    let position = |edge: usize, parameter: f64| {
        if parameter == 1.0 {
            PerimeterPosition {
                edge_index: (edge + 1) % count,
                parameter: 0.0,
            }
        } else {
            PerimeterPosition {
                edge_index: edge,
                parameter,
            }
        }
    };
    let same_position = |a: PerimeterPosition, b: PerimeterPosition| {
        a.edge_index == b.edge_index && a.parameter == b.parameter
    };
    for interval in &merged {
        let begin = position(interval.edge, interval.begin);
        let end = position(interval.edge, interval.end);
        if result.segments.is_empty()
            || !same_position(result.segments.last().expect("segments").end, begin)
        {
            result.segments.push(PerimeterSegment {
                points: vec![interval.first],
                edge_indices: Vec::new(),
                begin,
                end,
                strong_target: None,
                length: 0.0,
            });
        }
        let segment = result.segments.last_mut().expect("segments");
        segment.points.push(interval.last);
        segment.edge_indices.push(interval.edge);
        segment.end = end;
    }
    if result.segments.len() > 1
        && same_position(
            result.segments.last().expect("segments").end,
            result.segments[0].begin,
        )
    {
        // Only the artificial cut at vertex zero can join the last and
        // first intervals.
        let mut tail = result.segments.pop().expect("segments");
        let head = &mut result.segments[0];
        tail.points.extend(head.points.iter().skip(1).copied());
        tail.edge_indices.extend(head.edge_indices.iter().copied());
        tail.end = head.end;
        *head = tail;
    }
    // A full loop must cover every original edge, not merely have equal
    // endpoint coordinates.
    result.full_containment = merged.len() == count
        && merged.iter().enumerate().all(|(i, interval)| {
            interval.edge == i && interval.begin == 0.0 && interval.end == 1.0
        });
    // A touch on an inclined edge leaves a sub-micron gap. Treat the single
    // segment as full containment when the gap is shorter than the snapping
    // radius, or spans one vertex with both ends within it.
    if !result.full_containment && result.segments.len() == 1 {
        result.full_containment = single_segment_gap_containment(&result.segments[0], perimeter);
    }
    // Strong skips full containment; neither needs strong data for it.
    if !result.full_containment && is_strong(mode) {
        let compare_lengths = result.segments.len() > 1;
        for segment in &mut result.segments {
            prepare_strong_segment(segment, mode, compare_lengths);
        }
    }
    Ok(result)
}

/// Sub-micron-gap full containment for a single segment
/// (`PreciseSeam.cpp:488-517`): the uncovered length from the segment's
/// end forward to its begin is shorter than the snapping radius, or the
/// segment spans one vertex with both ends within it.
fn single_segment_gap_containment(segment: &PerimeterSegment, perimeter: &[Point]) -> bool {
    let count = perimeter.len();
    let first = segment.points[0];
    let last = *segment.points.last().expect("segment points");
    let limit = TOLERANCE_LINEAR as f64;
    let squared = |a: Point, b: Point| {
        let dx = a.x() as f64 - b.x() as f64;
        let dy = a.y() as f64 - b.y() as f64;
        dx * dx + dy * dy
    };
    if squared(first, last) >= 4.0 * limit * limit {
        return false;
    }
    let edge_length = |edge: usize| {
        let a = perimeter[edge];
        let b = perimeter[(edge + 1) % count];
        ((b.x() - a.x()) as f64).hypot((b.y() - a.y()) as f64)
    };
    let gap_length = |from: PerimeterPosition, to: PerimeterPosition| {
        if from.edge_index == to.edge_index && from.parameter <= to.parameter {
            return (to.parameter - from.parameter) * edge_length(from.edge_index);
        }
        let mut gap = (1.0 - from.parameter) * edge_length(from.edge_index);
        let mut edge = (from.edge_index + 1) % count;
        while gap < limit && edge != to.edge_index {
            gap += edge_length(edge);
            edge = (edge + 1) % count;
        }
        gap + to.parameter * edge_length(to.edge_index)
    };
    let within_snap = |a: Point, b: Point| squared(a, b) < limit * limit;
    let vertex = perimeter[segment.begin.edge_index];
    let around_one_vertex = (segment.end.edge_index + 1) % count == segment.begin.edge_index
        && within_snap(last, vertex)
        && within_snap(first, vertex);
    around_one_vertex || gap_length(segment.end, segment.begin) < limit
}

fn map_clipper_error(error: ClipperError) -> SliceError {
    match error {
        ClipperError::CoordinateOutOfRange => SliceError::InvalidInput(
            "precise seam clipping coordinate is outside the supported Clipper range".to_owned(),
        ),
    }
}
