//! Weak seam zones (`PreciseSeam.cpp:754-1036`): Enforced/Blocked/
//! Neutral helper volumes retype seam candidates inside their
//! intersection zone with the perimeter. Collection inserts zone
//! boundaries into the candidate polygon and subdivides enforced
//! edges; application retypes candidates last-write-wins, then the
//! central enforcer is reselected over the final typing
//! (`SeamPlacer.cpp:882-962`). Warning recording is omitted in this
//! slice.

use crate::{
    SliceError,
    geometry::{CoordinateScale, Point},
    project::PreciseSeamType,
    project_slice::seam_candidates::{PaintState, SeamCandidate},
};

use super::{
    PerimeterPosition, PreparedPerimeter, WeakModifier,
    extract::extract_perimeter_segments,
    insert::{insert_point_into_perimeter, refine_at_vertex},
};

/// `SeamPlacer.hpp:150` — enforced-edge subdivision step (mm).
const ENFORCER_OVERSAMPLING_MM: f64 = 0.2;
/// `SeamPlacer.hpp:141` — sharp-angle threshold for central picks.
const SHARP_ANGLE_THRESHOLD: f32 = 55.0 * std::f32::consts::PI / 180.0;

/// One weak zone on a perimeter (`PreciseSeam.hpp:143-154`).
/// Positions are source-perimeter provenance for preparation only.
pub(in crate::project_slice) struct WeakModifierSegment {
    paint: PaintState,
    left_point: Point,
    left_position: PerimeterPosition,
    right_point: Point,
    right_position: PerimeterPosition,
    whole_perimeter: bool,
}

/// `convert_weak_modifier_type` (`PreciseSeam.cpp:754-778`).
fn convert_weak_modifier_type(mode: PreciseSeamType) -> PaintState {
    match mode {
        PreciseSeamType::Enforced => PaintState::Enforced,
        PreciseSeamType::Blocked => PaintState::Blocked,
        PreciseSeamType::Neutral => PaintState::Neutral,
        // Unreachable by precondition (weak volumes only); listed to
        // keep the match exhaustive as upstream's switch does.
        PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right => {
            PaintState::Neutral
        }
    }
}

/// Collect every weak modifier's segments, insert zone boundaries,
/// refine boundary vertices and subdivide enforced edges
/// (`PreciseSeam.cpp:929-966` over `:780-927`). `perimeter` is the
/// mutable candidate polygon (no closing repeat); `prepared` must
/// describe it before any change.
pub(super) fn collect_weak_modifier_segments(
    weak: &[WeakModifier],
    perimeter: &mut Vec<Point>,
    prepared: &PreparedPerimeter,
    layer_id: usize,
    scale: CoordinateScale,
) -> Result<Vec<WeakModifierSegment>, SliceError> {
    let mut result = Vec::new();
    if weak.is_empty() || !prepared.valid {
        return Ok(result);
    }
    for modifier in weak {
        let Some(regions) = modifier.layers.get(layer_id) else {
            continue;
        };
        let extracted = extract_perimeter_segments(prepared, regions, modifier.mode)?;
        let paint = convert_weak_modifier_type(modifier.mode);
        // Full containment types the whole perimeter like painting
        // it all round (`PreciseSeam.cpp:953-958`).
        if extracted.full_containment {
            result.push(WeakModifierSegment {
                paint,
                left_point: Point::new(0, 0),
                left_position: PerimeterPosition {
                    edge_index: 0,
                    parameter: 0.0,
                },
                right_point: Point::new(0, 0),
                right_position: PerimeterPosition {
                    edge_index: 0,
                    parameter: 0.0,
                },
                whole_perimeter: true,
            });
            continue;
        }
        for segment in &extracted.segments {
            result.push(WeakModifierSegment {
                paint,
                left_point: segment.points[0],
                left_position: segment.begin,
                right_point: *segment.points.last().expect("segment points"),
                right_position: segment.end,
                whole_perimeter: false,
            });
        }
    }
    Ok(prepare_weak_modifier_segments(result, perimeter, scale))
}

/// Boundary insertion, refine helpers, last-write-wins edge typing
/// and enforced-edge subdivision (`PreciseSeam.cpp:780-927`).
fn prepare_weak_modifier_segments(
    mut result: Vec<WeakModifierSegment>,
    perimeter: &mut Vec<Point>,
    scale: CoordinateScale,
) -> Vec<WeakModifierSegment> {
    if result.is_empty() {
        return result;
    }
    // Insert boundaries in descending source order so pending edge
    // indices stay valid; modifier priority in `result` is unchanged.
    struct PointToInsert {
        segment_idx: usize,
        is_left: bool,
        edge_index: usize,
        parameter: f64,
    }
    let mut points_to_insert = Vec::with_capacity(result.len() * 2);
    for (seg_idx, segment) in result.iter().enumerate() {
        if segment.whole_perimeter {
            continue;
        }
        points_to_insert.push(PointToInsert {
            segment_idx: seg_idx,
            is_left: true,
            edge_index: segment.left_position.edge_index,
            parameter: segment.left_position.parameter,
        });
        points_to_insert.push(PointToInsert {
            segment_idx: seg_idx,
            is_left: false,
            edge_index: segment.right_position.edge_index,
            parameter: segment.right_position.parameter,
        });
    }
    points_to_insert.sort_by(|a, b| {
        b.edge_index
            .cmp(&a.edge_index)
            .then_with(|| b.parameter.total_cmp(&a.parameter))
    });
    for point in &points_to_insert {
        let segment = &mut result[point.segment_idx];
        let coords = if point.is_left {
            segment.left_point
        } else {
            segment.right_point
        };
        // A boundary close to an existing vertex snaps to it; the
        // final coordinates are what later steps look up.
        let (final_point, _) = insert_point_into_perimeter(coords, point.edge_index, perimeter);
        if point.is_left {
            segment.left_point = final_point;
        } else {
            segment.right_point = final_point;
        }
    }
    // Refine helpers at boundary vertices, scanning backwards so
    // insertions do not shift pending indices (size evaluated once).
    let original_len = perimeter.len();
    for poly_idx in (0..original_len).rev() {
        let mut refine_before = false;
        let mut refine_after = false;
        for segment in &result {
            if segment.whole_perimeter {
                continue;
            }
            refine_before |= perimeter[poly_idx] == segment.left_point;
            refine_after |= perimeter[poly_idx] == segment.right_point;
        }
        if refine_after {
            refine_at_vertex(poly_idx, 1, perimeter);
        }
        if refine_before {
            refine_at_vertex(poly_idx, -1, perimeter);
        }
    }
    // Per-edge zone types, lowest priority first: last write wins.
    // A zone covers edges [left, right); the edge from the right
    // boundary is outside and must not be subdivided.
    let mut edge_types = vec![PaintState::Neutral; perimeter.len()];
    let find_point_index =
        |point: Point| perimeter.iter().position(|&candidate| candidate == point);
    for segment in &result {
        if segment.whole_perimeter {
            edge_types.fill(segment.paint);
            continue;
        }
        let (Some(left_idx), Some(right_idx)) = (
            find_point_index(segment.left_point),
            find_point_index(segment.right_point),
        ) else {
            continue;
        };
        let mut idx = left_idx;
        loop {
            edge_types[idx] = segment.paint;
            if idx == right_idx {
                break;
            }
            idx = (idx + 1) % perimeter.len();
        }
    }
    // Without enforced edges nothing is subdivided.
    if !edge_types.contains(&PaintState::Enforced) {
        return result;
    }
    // Split enforced edges into segments of at most the oversampling
    // step, with truncating casts like upstream's `cast<coord_t>()`.
    let step_scaled = scale.scaled_delta(ENFORCER_OVERSAMPLING_MM);
    let count = perimeter.len();
    let mut new_points = Vec::with_capacity(count * 10);
    for i in 0..count {
        new_points.push(perimeter[i]);
        if edge_types[i] != PaintState::Enforced {
            continue;
        }
        let start = perimeter[i];
        let end = perimeter[(i + 1) % count];
        let edge_vec = [(end.x() - start.x()) as f64, (end.y() - start.y()) as f64];
        let edge_length = edge_vec[0].hypot(edge_vec[1]);
        if edge_length <= step_scaled {
            continue;
        }
        let num_segments = (edge_length / step_scaled).ceil() as usize;
        let actual_step = edge_length / num_segments as f64;
        let step_vec = [
            edge_vec[0] / edge_length * actual_step,
            edge_vec[1] / edge_length * actual_step,
        ];
        let mut current = [start.x() as f64, start.y() as f64];
        for _ in 1..num_segments {
            current[0] += step_vec[0];
            current[1] += step_vec[1];
            new_points.push(Point::new(current[0] as i64, current[1] as i64));
        }
    }
    *perimeter = new_points;
    result
}

/// Retype the candidates inside each zone in application order
/// (`PreciseSeam.cpp:968-1026`; the fully-blocked warning tail is
/// deferred with the warnings slice). Boundary lookup compares
/// unscaled candidate positions exactly like upstream.
pub(super) fn apply_weak_modifiers_to_perimeter(
    segments: &[WeakModifierSegment],
    candidates: &mut [SeamCandidate],
    scale: CoordinateScale,
) {
    if candidates.is_empty() {
        return;
    }
    let z = candidates[0].position.z;
    let count = candidates.len();
    for segment in segments {
        if segment.whole_perimeter {
            for candidate in candidates.iter_mut() {
                candidate.paint = segment.paint;
            }
            continue;
        }
        let (Some(left_idx), Some(right_idx)) = (
            find_candidate(candidates, segment.left_point, scale, z),
            find_candidate(candidates, segment.right_point, scale, z),
        ) else {
            continue;
        };
        let mut idx = left_idx;
        loop {
            candidates[idx].paint = segment.paint;
            if idx == right_idx {
                break;
            }
            idx = (idx + 1) % count;
        }
    }
}

fn find_candidate(
    candidates: &[SeamCandidate],
    point: Point,
    scale: CoordinateScale,
    z: f32,
) -> Option<usize> {
    let target_x = scale.unscale(point.x()) as f32;
    let target_y = scale.unscale(point.y()) as f32;
    candidates.iter().position(|candidate| {
        candidate.position.x == target_x
            && candidate.position.y == target_y
            && candidate.position.z == z
    })
}

/// Clear paint centrals, retype the zones, and reselect the
/// central enforcer over the final typing
/// (`SeamPlacer.cpp:882-962`).
pub(in crate::project_slice) fn apply_weak_zones(
    segments: &[WeakModifierSegment],
    candidates: &mut [SeamCandidate],
    scale: CoordinateScale,
) {
    if segments.is_empty() {
        return;
    }
    for candidate in candidates.iter_mut() {
        candidate.central_enforcer = false;
    }
    apply_weak_modifiers_to_perimeter(segments, candidates, scale);
    if candidates
        .iter()
        .any(|candidate| candidate.paint == PaintState::Enforced)
    {
        select_central_enforcer(candidates);
    }
}

/// Mark the middle candidate of the longest enforced patch (or its
/// middle sharp-angle candidate) as central enforcer
/// (`SeamPlacer.cpp:888-962`, without the exact-paint-interval
/// middle refinement). Callers clear previous central flags first.
pub(super) fn select_central_enforcer(candidates: &mut [SeamCandidate]) {
    let count = candidates.len();
    if count == 0 {
        return;
    }
    let enforced_at = |idx: usize| candidates[idx].paint == PaintState::Enforced;
    let mut patches: Vec<usize> = Vec::new();
    for i in 0..count {
        let next = (i + 1) % count;
        if enforced_at(i) != enforced_at(next) {
            patches.push(next);
        }
    }
    // Empty means the whole perimeter is enforced (or none is): no
    // patch boundary exists and nothing is selected.
    if patches.is_empty() {
        return;
    }
    // A first transition into a non-enforced point marks a patch
    // end; rotate it to the end so patches start enforced.
    let start_on_second = !enforced_at(patches[0]);
    if start_on_second {
        let first = patches[0];
        patches.push(first);
    }
    let patch_len = |start: usize, end: usize| {
        if end < start {
            count - (start - end)
        } else {
            end - start
        }
    };
    let mut longest_patch = (0_usize, 0_usize);
    let mut patch_idx = if start_on_second { 1 } else { 0 };
    while patch_idx + 1 < patches.len() {
        let current = (patches[patch_idx], patches[patch_idx + 1]);
        if patch_len(current.0, current.1) > patch_len(longest_patch.0, longest_patch.1) {
            longest_patch = current;
        }
        patch_idx += 2;
    }
    let mut viable: Vec<usize> = Vec::new();
    let mut sharp: Vec<usize> = Vec::new();
    let mut idx = longest_patch.0;
    while idx != longest_patch.1 {
        viable.push(idx);
        if candidates[idx].local_ccw_angle.abs() > SHARP_ANGLE_THRESHOLD {
            sharp.push(idx);
        }
        idx = (idx + 1) % count;
    }
    if viable.is_empty() {
        return;
    }
    let central = if sharp.is_empty() {
        viable[viable.len() / 2]
    } else {
        sharp[sharp.len() / 2]
    };
    candidates[central].central_enforcer = true;
}
