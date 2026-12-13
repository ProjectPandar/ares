//! Rare-case end-cut repair (`PreciseSeam.cpp:248-307`).

use crate::geometry::Point;

use super::super::TOLERANCE_SQUARED;
use super::squared_distance;

fn close(a: Point, b: Point) -> bool {
    // Strict comparison matches the vertex snapping in
    // `insert_point_into_perimeter`.
    squared_distance(a, b) < TOLERANCE_SQUARED as f64
}

/// One end-cut snap target (`PreciseSeam.cpp:256-307`): scan the whole
/// perimeter before deciding, so a real vertex anywhere vetoes the snap and
/// an ambiguity does not pre-empt the neighbour rule.
fn snap_target(cut: Point, neighbour: Point, perimeter: &[Point]) -> Option<Point> {
    if cut == neighbour {
        return None;
    }
    let count = perimeter.len();
    if perimeter.contains(&cut) {
        return None; // A real vertex, not a rounded cut.
    }
    let mut neighbour_is_vertex = false;
    let mut ambiguous = false;
    let mut target: Option<Point> = None;
    for (j, vertex) in perimeter.iter().enumerate() {
        if *vertex != neighbour {
            continue;
        }
        neighbour_is_vertex = true;
        for candidate in [
            perimeter[(j + count - 1) % count],
            perimeter[(j + 1) % count],
        ] {
            if !close(cut, candidate) {
                continue;
            }
            if target.is_some_and(|existing| existing != candidate) {
                ambiguous = true;
            }
            target = Some(candidate);
        }
    }
    // A cut between two arbitrary points of one edge is not this rounding
    // case.
    if !neighbour_is_vertex {
        return None;
    }
    // The neighbour itself takes precedence, even when both of its chain
    // vertices are close too (and ambiguity was seen).
    if close(cut, neighbour) {
        return Some(neighbour);
    }
    // Two different edge-start candidates: keep the failure rather than
    // guess.
    if ambiguous {
        return None;
    }
    target
}

/// Rare-case repair, run only after binding has failed
/// (`PreciseSeam.cpp:248-307`).
pub(super) fn snap_cuts_to_adjacent_vertices(
    fragment: &mut Vec<Point>,
    perimeter: &[Point],
) -> bool {
    let mut changed = false;
    if fragment.len() >= 2 {
        let neighbour = fragment[1];
        if let Some(target) = snap_target(fragment[0], neighbour, perimeter) {
            if target == neighbour {
                fragment.remove(0);
            } else {
                fragment[0] = target;
            }
            changed = true;
        }
    }
    if fragment.len() >= 2 {
        let last_index = fragment.len() - 1;
        let neighbour = fragment[last_index - 1];
        if let Some(target) = snap_target(fragment[last_index], neighbour, perimeter) {
            if target == neighbour {
                fragment.pop();
            } else {
                fragment[last_index] = target;
            }
            changed = true;
        }
    }
    changed
}
