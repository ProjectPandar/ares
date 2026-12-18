// Wall-line ordering from OrcaSlicer v2.4.2
// `PerimeterGenerator::process_arachne`
// (`PerimeterGenerator.cpp:2269-2440`): flattens generated walls inner-to-
// outer (or outer-to-inner), applies the `WallToolPaths::getRegionOrder`
// constraints (`WallToolPaths.cpp:809-903`) and greedily chains the remaining
// candidates by distance, scanning open walls first. The inner-outer-inner
// sandwich reordering (`:2404-2464`) stays a typed-rejected scope.

use crate::{
    arachne::{ExtrusionLine, wall_toolpaths::region_order::get_region_order},
    geometry::{Point, fixed_gcc_sort_by},
};

use super::traverse::PerimeterGeneratorArachneExtrusion;

pub(in crate::project_slice) fn order_walls(
    perimeters: &[Vec<ExtrusionLine>],
    outer_wall_first: bool,
) -> Vec<PerimeterGeneratorArachneExtrusion> {
    // `PerimeterGenerator.cpp:2269-2281`: default inner-to-outer walk.
    let indexes = if outer_wall_first {
        (0..perimeters.len()).collect::<Vec<_>>()
    } else {
        (0..perimeters.len()).rev().collect::<Vec<_>>()
    };
    let all_extrusions = indexes
        .into_iter()
        .filter(|perimeter_idx| !perimeters[*perimeter_idx].is_empty())
        .flat_map(|perimeter_idx| perimeters[perimeter_idx].iter().cloned())
        .collect::<Vec<_>>();

    // Blocked/blocking constraint graph from `extrusions_constrains`
    // (`PerimeterGenerator.cpp:2283-2299`).
    let references = all_extrusions.iter().collect::<Vec<_>>();
    let mut blocked = vec![0_usize; all_extrusions.len()];
    let mut blocking = vec![Vec::new(); all_extrusions.len()];
    for (before, after) in get_region_order(&references, outer_wall_first) {
        blocked[after] += 1;
        blocking[before].push(after);
    }

    // Greedy candidate selection (`PerimeterGenerator.cpp:2301-2340`).
    let meta: Vec<(Option<Point>, bool)> = all_extrusions
        .iter()
        .map(|line| (line.junctions.first().map(|j| j.point), line.is_closed))
        .collect();
    let mut processed = vec![false; all_extrusions.len()];
    let mut current_position = meta
        .first()
        .and_then(|(point, _)| *point)
        .unwrap_or_else(|| Point::new(0, 0));
    let mut ordered = Vec::with_capacity(all_extrusions.len());
    let mut available = Vec::with_capacity(all_extrusions.len());
    while ordered.len() < all_extrusions.len() {
        let has_open_after_closed = collect_available(&mut available, &processed, &blocked, &meta);
        // Preserve the libstdc++ candidate permutation (`PerimeterGenerator.cpp:2952-2960`).
        // Below the insertion-sort threshold (<= 16), `fixed_gcc_sort_by` is stable and a no-op
        // whenever no open candidate follows a closed candidate.
        if available.len() > 16 || has_open_after_closed {
            fixed_gcc_sort_by(&mut available, |&a, &b| !meta[a].1 && meta[b].1);
        }

        let best_candidate = pick_best_candidate(&available, &meta, current_position);

        // `PerimeterGenerator.cpp:2342-2348`.
        let best_path = &all_extrusions[best_candidate];
        ordered.push(PerimeterGeneratorArachneExtrusion {
            extrusion: best_path.clone(),
            is_contour: best_path.is_contour(),
        });
        processed[best_candidate] = true;
        for unlocked in &blocking[best_candidate] {
            blocked[*unlocked] -= 1;
        }
        if let Some(junction) = best_path
            .junctions
            .first()
            .filter(|_| best_path.is_closed)
            .or_else(|| best_path.junctions.last())
        {
            current_position = junction.point;
        }
    }
    ordered
}

fn collect_available(
    available: &mut Vec<usize>,
    processed: &[bool],
    blocked: &[usize],
    meta: &[(Option<Point>, bool)],
) -> bool {
    available.clear();
    let mut seen_closed = false;
    let mut has_open_after_closed = false;
    for candidate in 0..meta.len() {
        if processed[candidate] || blocked[candidate] != 0 {
            continue;
        }
        if meta[candidate].1 {
            seen_closed = true;
        } else if seen_closed {
            has_open_after_closed = true;
        }
        available.push(candidate);
    }
    has_open_after_closed
}

fn pick_best_candidate(
    available: &[usize],
    meta: &[(Option<Point>, bool)],
    current_position: Point,
) -> usize {
    let mut best_candidate = 0;
    let mut best_dist_sq = f64::INFINITY;
    let mut best_distance = f64::INFINITY;
    let mut is_best_closed = false;

    for &candidate in available {
        let (first_point, is_closed) = meta[candidate];
        // No vertices: plan it in last (`:2318-2322`).
        let Some(point) = first_point else {
            if best_distance == f64::INFINITY {
                best_candidate = candidate;
                is_best_closed = is_closed;
            }
            continue;
        };
        // `distance_sqr` is a plain distance upstream (`:2324-2327`, `.norm()` of the offset).
        let dx = current_position.x() - point.x();
        let dy = current_position.y() - point.y();
        let dist_sq = dx as f64 * dx as f64 + dy as f64 * dy as f64;
        if dist_sq >= best_dist_sq {
            continue;
        }
        let distance = dist_sq.sqrt();
        if distance >= best_distance {
            continue;
        }
        if is_closed || best_distance != f64::INFINITY || !is_best_closed {
            best_candidate = candidate;
            best_dist_sq = dist_sq;
            best_distance = distance;
            is_best_closed = is_closed;
        }
    }
    best_candidate
}
