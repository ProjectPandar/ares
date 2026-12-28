use crate::{
    geometry::{CoordinateScale, Point},
    project_slice::seam_candidates::{PaintState, SeamCandidate},
};

use super::super::PreciseSeamWarnings;
use super::WeakModifierSegment;

/// Retype the candidates inside each zone in application order
/// (`PreciseSeam.cpp:968-1026`). Boundary lookup compares unscaled
/// candidate positions exactly like upstream.
pub(super) fn apply_weak_modifiers_to_perimeter(
    segments: &[WeakModifierSegment],
    candidates: &mut [SeamCandidate],
    scale: CoordinateScale,
    warnings: &PreciseSeamWarnings,
) -> bool {
    if candidates.is_empty() {
        return false;
    }
    let mut enforced = false;
    let z = candidates[0].position.z;
    let count = candidates.len();
    for segment in segments {
        if segment.whole_perimeter {
            for candidate in candidates.iter_mut() {
                candidate.paint = segment.paint;
            }
            if segment.paint == PaintState::Enforced {
                enforced = true;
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
        if segment.paint == PaintState::Enforced {
            enforced = true;
        }
    }
    let Some(last_whole) = segments
        .iter()
        .rev()
        .find(|segment| segment.whole_perimeter)
    else {
        return enforced;
    };
    if last_whole.paint == PaintState::Blocked
        && candidates
            .iter()
            .all(|candidate| candidate.paint == PaintState::Blocked)
    {
        warnings.mark_fully_blocked(last_whole.modifier);
    }
    enforced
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

/// Retype the zones in application order
/// (`SeamPlacer.cpp:882-958`); central selection runs once afterwards.
pub(in crate::project_slice) fn apply_weak_zones(
    segments: &[WeakModifierSegment],
    candidates: &mut [SeamCandidate],
    scale: CoordinateScale,
    warnings: &PreciseSeamWarnings,
) -> bool {
    if segments.is_empty() {
        return false;
    }
    apply_weak_modifiers_to_perimeter(segments, candidates, scale, warnings)
}
