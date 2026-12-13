//! Fragment binding (`PreciseSeam.cpp:81-365`,
//! `GCode/PreciseSeamInternal.hpp`): tie clipped polyline fragments back to
//! source perimeter edges as parameter intervals. Binding intermediates
//! retain source edge identity until segment assembly.

use crate::geometry::{Point, Polyline};

mod snap;

use snap::snap_cuts_to_adjacent_vertices;

use super::{MACHINE_PRECISION_SQUARED, TOLERANCE_LINEAR};

/// Binding intermediate retaining source edge identity
/// (`PreciseSeamInternal.hpp:11-18`).
#[derive(Clone, Debug)]
pub(super) struct ClippedEdgeInterval {
    pub(super) edge: usize,
    pub(super) begin: f64,
    pub(super) end: f64,
    pub(super) first: Point,
    pub(super) last: Point,
}

pub(super) fn squared_distance(a: Point, b: Point) -> f64 {
    let dx = a.x() as f64 - b.x() as f64;
    let dy = a.y() as f64 - b.y() as f64;
    dx * dx + dy * dy
}

/// Use the existing clipping tolerance only to recover rounded coordinates,
/// not to bridge gaps between intervals (`PreciseSeam.cpp:81-95`).
fn parameter_on_edge(point: Point, a: Point, b: Point) -> Option<f64> {
    // Original vertices need no floating-point projection.
    if point == a {
        return Some(0.0);
    }
    if point == b {
        return Some(1.0);
    }
    let direction = [b.x() as f64 - a.x() as f64, b.y() as f64 - a.y() as f64];
    let offset = [
        point.x() as f64 - a.x() as f64,
        point.y() as f64 - a.y() as f64,
    ];
    let squared_length = direction[0] * direction[0] + direction[1] * direction[1];
    if squared_length == 0.0 {
        return None;
    }
    let parameter =
        ((offset[0] * direction[0] + offset[1] * direction[1]) / squared_length).clamp(0.0, 1.0);
    let residual = [
        offset[0] - parameter * direction[0],
        offset[1] - parameter * direction[1],
    ];
    if residual[0] * residual[0] + residual[1] * residual[1] > MACHINE_PRECISION_SQUARED {
        return None;
    }
    Some(parameter)
}

fn interval_on_edge(
    first: Point,
    last: Point,
    edge: usize,
    perimeter: &[Point],
) -> Option<ClippedEdgeInterval> {
    let count = perimeter.len();
    let a = perimeter[edge];
    let b = perimeter[(edge + 1) % count];
    let t0 = parameter_on_edge(first, a, b)?;
    // Reject this edge before projecting the second point when the first is
    // outside.
    let t1 = parameter_on_edge(last, a, b)?;
    if t0 == t1 {
        return None;
    }
    let mut interval = ClippedEdgeInterval {
        edge,
        begin: t0,
        end: t1,
        first,
        last,
    };
    if interval.begin > interval.end {
        std::mem::swap(&mut interval.begin, &mut interval.end);
        std::mem::swap(&mut interval.first, &mut interval.last);
    }
    // Canonical endpoints make adjacent original edges join at their shared
    // vertex.
    if interval.begin == 0.0 {
        interval.first = a;
    }
    if interval.end == 1.0 {
        interval.last = b;
    }
    Some(interval)
}

fn step(index: usize, forward: bool, count: usize) -> usize {
    if forward {
        (index + 1) % count
    } else {
        (index + count - 1) % count
    }
}

/// One anchor/direction attempt of the exact pass: interior fragment points
/// must equal consecutive perimeter vertices. Returns the intervals this
/// attempt commits (first cut, whole middle edges, last cut) on a complete
/// match, else `None` so rejected anchors leave no intervals
/// (`PreciseSeam.cpp:133-168`).
fn exact_anchor(
    fragment: &[Point],
    perimeter: &[Point],
    anchor: usize,
    forward: bool,
) -> Option<Vec<ClippedEdgeInterval>> {
    let size = fragment.len();
    let count = perimeter.len();
    let mut last_vertex = anchor;
    for point in &fragment[2..size - 1] {
        last_vertex = step(last_vertex, forward, count);
        if *point != perimeter[last_vertex] {
            return None;
        }
    }
    let first_edge = if forward {
        (anchor + count - 1) % count
    } else {
        anchor
    };
    let last_edge = if forward {
        last_vertex
    } else {
        (last_vertex + count - 1) % count
    };
    let first = interval_on_edge(fragment[0], fragment[1], first_edge, perimeter)?;
    let end = interval_on_edge(fragment[size - 2], fragment[size - 1], last_edge, perimeter)?;
    let mut intervals = vec![first];
    let mut vertex = anchor;
    for _ in 2..size - 1 {
        let adjacent = step(vertex, forward, count);
        let edge = if forward { vertex } else { adjacent };
        intervals.push(ClippedEdgeInterval {
            edge,
            begin: 0.0,
            end: 1.0,
            first: perimeter[edge],
            last: perimeter[(edge + 1) % count],
        });
        vertex = adjacent;
    }
    intervals.push(end);
    Some(intervals)
}

/// Interior clipping vertices normally retain the exact source coordinates.
/// Only the two cut endpoints need projection; a failed sequence tries the
/// next anchor (`PreciseSeam.cpp:122-170`).
fn append_exact_fragment(
    fragment: &[Point],
    perimeter: &[Point],
    intervals: &mut Vec<ClippedEdgeInterval>,
) -> bool {
    let size = fragment.len();
    let count = perimeter.len();
    debug_assert!(size >= 3);
    // A longer sequence cannot be one exact pass over this contour.
    if size > count + 2 {
        return false;
    }
    for anchor in 0..count {
        if fragment[1] != perimeter[anchor] {
            continue;
        }
        // Clipping may return either direction, independent of contour
        // winding.
        for forward in [true, false] {
            if let Some(mut committed) = exact_anchor(fragment, perimeter, anchor, forward) {
                intervals.append(&mut committed);
                return true;
            }
        }
    }
    false
}

fn is_forward(movement: [f64; 2], candidate: &ClippedEdgeInterval, perimeter: &[Point]) -> bool {
    let count = perimeter.len();
    let edge_start = perimeter[candidate.edge];
    let edge_end = perimeter[(candidate.edge + 1) % count];
    let edge = [
        edge_end.x() as f64 - edge_start.x() as f64,
        edge_end.y() as f64 - edge_start.y() as f64,
    ];
    movement[0] * edge[0] + movement[1] * edge[1] > 0.0
}

/// The continuation interval for one fragment pair after the first pair has
/// bound (`PreciseSeam.cpp:198-230`): same edge with the shared parameter
/// reused, or the neighbour edge when crossing at their shared vertex.
fn continuation_interval(
    pair: (Point, Point),
    movement: [f64; 2],
    previous: &ClippedEdgeInterval,
    forward: bool,
    perimeter: &[Point],
) -> Option<ClippedEdgeInterval> {
    let count = perimeter.len();
    let end = if forward {
        previous.end
    } else {
        previous.begin
    };
    let mut matched = interval_on_edge(pair.0, pair.1, previous.edge, perimeter);
    if matched
        .as_ref()
        .is_some_and(|candidate| is_forward(movement, candidate, perimeter) != forward)
    {
        matched = None;
    }
    // The shared point is the previous pair's last point on the same edge,
    // so continuity holds by construction. Reuse its parameter rather than
    // comparing a recomputed one.
    if let Some(candidate) = &mut matched {
        if forward {
            candidate.begin = end;
        } else {
            candidate.end = end;
        }
        return Some(candidate.clone());
    }
    // Crossing to the neighbor is allowed only at their actual shared
    // vertex.
    let vertex = if forward {
        (previous.edge + 1) % count
    } else {
        previous.edge
    };
    if end != if forward { 1.0 } else { 0.0 } || pair.0 != perimeter[vertex] {
        return None;
    }
    let edge = if forward {
        vertex
    } else {
        (previous.edge + count - 1) % count
    };
    let matched = interval_on_edge(pair.0, pair.1, edge, perimeter)?;
    if is_forward(movement, &matched, perimeter) != forward {
        return None;
    }
    Some(matched)
}

/// The first suitable edge defines orientation; overlapping visits are
/// unsupported (`PreciseSeam.cpp:190-201`).
fn first_interval(
    pair: (Point, Point),
    movement: [f64; 2],
    perimeter: &[Point],
) -> Option<(ClippedEdgeInterval, bool)> {
    for edge in 0..perimeter.len() {
        if let Some(candidate) = interval_on_edge(pair.0, pair.1, edge, perimeter) {
            let forward = is_forward(movement, &candidate, perimeter);
            return Some((candidate, forward));
        }
    }
    None
}

/// Find the first edge once, then follow the contour without restarting a
/// global search (`PreciseSeam.cpp:173-233`).
fn append_projected_fragment(
    fragment: &[Point],
    perimeter: &[Point],
    intervals: &mut Vec<ClippedEdgeInterval>,
) -> bool {
    let original_size = intervals.len();
    let mut forward = true;
    for i in 1..fragment.len() {
        if fragment[i - 1] == fragment[i] {
            continue;
        }
        let pair = (fragment[i - 1], fragment[i]);
        let movement = [
            pair.1.x() as f64 - pair.0.x() as f64,
            pair.1.y() as f64 - pair.0.y() as f64,
        ];
        let matched = if intervals.len() == original_size {
            match first_interval(pair, movement, perimeter) {
                Some((candidate, is_forward)) => {
                    forward = is_forward;
                    Some(candidate)
                }
                None => None,
            }
        } else {
            let previous = intervals.last().expect("non-empty intervals").clone();
            continuation_interval(pair, movement, &previous, forward, perimeter)
        };
        let Some(matched) = matched else {
            // Never leave a partial fragment or discard earlier successful
            // fragments.
            intervals.truncate(original_size);
            return false;
        };
        intervals.push(matched);
    }
    intervals.len() > original_size
}

/// Exact binding first, projection as the general path; both leave
/// intervals unchanged on failure (`PreciseSeam.cpp:236-243`).
fn bind_fragment(
    fragment: &[Point],
    perimeter: &[Point],
    intervals: &mut Vec<ClippedEdgeInterval>,
) -> bool {
    if fragment.len() > 2 && append_exact_fragment(fragment, perimeter, intervals) {
        return true;
    }
    append_projected_fragment(fragment, perimeter, intervals)
}

/// Binds one fragment. After a failure it tries the rare-case repair and
/// the contact rule; returns false when the fragment is discarded
/// (`PreciseSeam.cpp:321-365`, warning logging omitted in this slice —
/// only the discarded count is retained).
pub(super) fn append_fragment(
    fragment: &[Point],
    perimeter: &[Point],
    intervals: &mut Vec<ClippedEdgeInterval>,
) -> bool {
    if bind_fragment(fragment, perimeter, intervals) {
        return true;
    }
    // Rare-case fallback: repair the end cuts and retry once.
    let mut cleaned = fragment.to_vec();
    if snap_cuts_to_adjacent_vertices(&mut cleaned, perimeter)
        && cleaned.len() >= 2
        && bind_fragment(&cleaned, perimeter, intervals)
    {
        return true;
    }
    // A failed fragment shorter than the snapping radius is a contact:
    // insertion would collapse it to one point anyway, so accept it
    // instead of reporting a failure.
    Polyline::new(fragment.to_vec()).length() < TOLERANCE_LINEAR as f64
}
