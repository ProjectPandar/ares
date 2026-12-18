use crate::geometry::{
    BoundingBox, ClipperError, JoinType, Line, Polygon, intersection_polygons_paths, offset_paths,
};

use super::{
    anchored_polygon::{BridgeSampling, construct_anchored_polygon},
    candidate_anchored_bridge::CandidateAnchoredBridge,
    types::CandidateSurface,
};

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct CollisionResolvedCandidateBridge {
    pub(in crate::project_slice) boundary_lines: Vec<Line>,
    pub(in crate::project_slice) bridging_area: Vec<Polygon>,
    pub(in crate::project_slice) bridging_angle: f64,
}

pub(in crate::project_slice) fn reconstruct_candidate_bridge_collision(
    area_to_be_bridge: &[Polygon],
    initial: CandidateAnchoredBridge,
    (sampling, bridging_angle): (BridgeSampling, f64),
    completed_surfaces: &[CandidateSurface],
) -> Result<CollisionResolvedCandidateBridge, ClipperError> {
    let CandidateAnchoredBridge {
        boundary_lines,
        bridging_area,
    } = initial;
    if completed_surfaces.is_empty() || bridging_area.is_empty() {
        return Ok(CollisionResolvedCandidateBridge {
            boundary_lines,
            bridging_area,
            bridging_angle,
        });
    }

    let delta = (3.0_f64 * sampling.spacing as f64) as f32;
    let expanded_area = offset_paths(&bridging_area, delta, JoinType::Miter, 3.0)?;
    let Some(expanded_bounds) = BoundingBox::from_polygons(&expanded_area) else {
        return Ok(CollisionResolvedCandidateBridge {
            boundary_lines,
            bridging_area,
            bridging_angle,
        });
    };

    let mut selected_angle = None;
    for surface in completed_surfaces {
        let Some(surface_bounds) = BoundingBox::from_polygons(&surface.new_polygons) else {
            continue;
        };
        if !boxes_overlap(expanded_bounds, surface_bounds) {
            continue;
        }
        if !intersection_polygons_paths(&surface.new_polygons, &expanded_area)?.is_empty() {
            selected_angle = Some(surface.bridge_angle);
            break;
        }
    }

    let (bridging_area, bridging_angle) = if let Some(selected_angle) = selected_angle {
        (
            construct_anchored_polygon(
                area_to_be_bridge,
                &boundary_lines,
                selected_angle,
                sampling,
                0,
            )?,
            selected_angle,
        )
    } else {
        (bridging_area, bridging_angle)
    };

    Ok(CollisionResolvedCandidateBridge {
        boundary_lines,
        bridging_area,
        bridging_angle,
    })
}

fn boxes_overlap(a: BoundingBox, b: BoundingBox) -> bool {
    a.min().x() <= b.max().x()
        && a.max().x() >= b.min().x()
        && a.min().y() <= b.max().y()
        && a.max().y() >= b.min().y()
}
