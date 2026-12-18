use crate::geometry::{
    BoundingBox, ClipperError, Coord, CoordinateScale, JoinType, Polygon,
    clip_clipper_polygons_with_subject_bbox, difference_polygons_paths,
    intersection_polygons_paths, offset_paths, opening_paths, union_polygons_paths_pair,
};

use super::{
    anchored_polygon::{BridgeSampling, construct_anchored_polygon},
    candidate_collision_reconstruction::CollisionResolvedCandidateBridge,
};

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct PostprocessedCandidateBridge {
    pub(in crate::project_slice) bridging_area: Vec<Polygon>,
    pub(in crate::project_slice) bridging_angle: f64,
    pub(in crate::project_slice) expansion_area: Vec<Polygon>,
}

pub(in crate::project_slice) fn postprocess_candidate_bridge(
    collision_resolved: CollisionResolvedCandidateBridge,
    expansion_area: Vec<Polygon>,
    (limiting_area, total_fill_area, total_top_area): (&[Polygon], &[Polygon], &[Polygon]),
    (sampling, scale): (BridgeSampling, CoordinateScale),
) -> Result<PostprocessedCandidateBridge, ClipperError> {
    let CollisionResolvedCandidateBridge {
        boundary_lines,
        bridging_area,
        bridging_angle,
    } = collision_resolved;
    if bridging_area.is_empty() {
        return Ok(PostprocessedCandidateBridge {
            bridging_area,
            bridging_angle,
            expansion_area,
        });
    }
    let opening_delta = (sampling.spacing as f64 * 0.75_f64) as f32;
    let closing_delta = sampling.spacing as f32;

    let bridging_area = opening_paths(
        &bridging_area,
        opening_delta,
        opening_delta,
        JoinType::Miter,
        3.0,
    )?;
    if bridging_area.is_empty() {
        return Ok(PostprocessedCandidateBridge {
            bridging_area,
            bridging_angle,
            expansion_area,
        });
    }
    let expanded = offset_paths(&bridging_area, closing_delta, JoinType::Miter, 3.0)?;
    let mut bridging_area = offset_paths(&expanded, -closing_delta, JoinType::Miter, 3.0)?;
    // PrintObject.cpp:3998–4003 restores contacts without resmoothing them.
    if let Some(overlap) = sampling.restore_overlap
        && !bridging_area.is_empty()
    {
        let restored = construct_anchored_polygon(
            &bridging_area,
            &boundary_lines,
            bridging_angle,
            sampling,
            overlap,
        )?;
        bridging_area = union_polygons_paths_pair(&bridging_area, &restored)?;
    }
    let expansion_area = if !bridging_area.is_empty() {
        // PrintObject.cpp:4007–4011 reuses the resulting bounds for all three clips.
        let bounds = BoundingBox::from_polygons(&bridging_area)
            .expect("bridge polygons have nonempty contours")
            .inflated(scale.scaled_delta(1e-4) as Coord);
        let limiting_area = clip_clipper_polygons_with_subject_bbox(limiting_area, bounds);
        bridging_area = intersection_polygons_paths(&bridging_area, &limiting_area)?;
        if !bridging_area.is_empty() {
            let total_fill_area = clip_clipper_polygons_with_subject_bbox(total_fill_area, bounds);
            bridging_area = intersection_polygons_paths(&bridging_area, &total_fill_area)?;
        }
        if !bridging_area.is_empty() && !total_top_area.is_empty() {
            let total_top_area = clip_clipper_polygons_with_subject_bbox(total_top_area, bounds);
            if !total_top_area.is_empty() {
                bridging_area = difference_polygons_paths(&bridging_area, &total_top_area)?;
            }
        }
        if bridging_area.is_empty() || expansion_area.is_empty() {
            expansion_area
        } else {
            // PrintObject.cpp:4013-4018 (`split_near`): cut only overlapping polygons.
            let cut_bounds = BoundingBox::from_polygons(&bridging_area)
                .expect("bridge polygons have nonempty contours")
                .inflated(scale.scaled_delta(1e-4) as Coord);
            split_and_diff_expansion(expansion_area, &bridging_area, cut_bounds)?
        }
    } else {
        expansion_area
    };

    Ok(PostprocessedCandidateBridge {
        bridging_area,
        bridging_angle,
        expansion_area,
    })
}

fn split_and_diff_expansion(
    expansion_area: Vec<Polygon>,
    bridging_area: &[Polygon],
    bounds: BoundingBox,
) -> Result<Vec<Polygon>, ClipperError> {
    let mut kept = Vec::with_capacity(expansion_area.len());
    let mut cut = Vec::new();
    for polygon in expansion_area {
        if BoundingBox::from_polygon(&polygon).is_some_and(|b| {
            b.min().x() <= bounds.max().x()
                && b.max().x() >= bounds.min().x()
                && b.min().y() <= bounds.max().y()
                && b.max().y() >= bounds.min().y()
        }) {
            cut.push(polygon);
        } else {
            kept.push(polygon);
        }
    }
    if !cut.is_empty() {
        kept.extend(difference_polygons_paths(&cut, bridging_area)?);
    }
    Ok(kept)
}
