use crate::{
    geometry::{CoordinateScale, Point},
    project_slice::seam_candidates::{PaintState, SeamCandidate},
};

use super::super::PreciseSeamWarnings;
use super::{SHARP_ANGLE_THRESHOLD, WeakModifierSegment};

/// Retype the candidates inside each zone in application order
/// (`PreciseSeam.cpp:968-1026`). Boundary lookup compares unscaled
/// candidate positions exactly like upstream.
pub(super) fn apply_weak_modifiers_to_perimeter(
    segments: &[WeakModifierSegment],
    candidates: &mut [SeamCandidate],
    scale: CoordinateScale,
    warnings: &PreciseSeamWarnings,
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
    let Some(last_whole) = segments
        .iter()
        .rev()
        .find(|segment| segment.whole_perimeter)
    else {
        return;
    };
    if last_whole.paint != PaintState::Blocked {
        return;
    }
    if candidates
        .iter()
        .all(|candidate| candidate.paint == PaintState::Blocked)
    {
        warnings.mark_fully_blocked(last_whole.modifier);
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
    warnings: &PreciseSeamWarnings,
) {
    if segments.is_empty() {
        return;
    }
    for candidate in candidates.iter_mut() {
        candidate.central_enforcer = false;
    }
    apply_weak_modifiers_to_perimeter(segments, candidates, scale, warnings);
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
