use super::candidate_bridge_area::CandidateBridgeArea;
use crate::geometry::{ClipperError, Coord, JoinType, Polygon, Polyline, offset_paths};

const MITER_LIMIT: f64 = 3.0;

pub(in crate::project_slice) fn prepare_total_boundary_polylines(
    total_fill_area: &[Polygon],
    scaled_spacing: Coord,
) -> Result<Vec<Polyline>, ClipperError> {
    let total_delta = 1.3_f32 * scaled_spacing as f32;
    debug_assert!(total_delta > 0.0);
    let total_boundaries =
        offset_paths(total_fill_area, total_delta, JoinType::Miter, MITER_LIMIT)?;
    Ok(into_closed_polylines(total_boundaries))
}

pub(in crate::project_slice) fn prepare_candidate_boundary_polylines_with_total(
    candidate_area: &CandidateBridgeArea,
    total_boundaries: &[Polyline],
    scaled_spacing: Coord,
) -> Result<Option<Vec<Polyline>>, ClipperError> {
    if candidate_area.area_to_be_bridge.is_empty() {
        return Ok(None);
    }
    let limiting_delta = 0.3_f32 * scaled_spacing as f32;
    debug_assert!(limiting_delta > 0.0);
    let limiting_boundaries = offset_paths(
        &candidate_area.limiting_area,
        limiting_delta,
        JoinType::Miter,
        MITER_LIMIT,
    )?;
    let mut boundaries = Vec::with_capacity(total_boundaries.len() + limiting_boundaries.len());
    boundaries.extend_from_slice(total_boundaries);
    boundaries.extend(into_closed_polylines(limiting_boundaries));
    Ok(Some(boundaries))
}

fn into_closed_polylines(polygons: Vec<Polygon>) -> Vec<Polyline> {
    polygons
        .into_iter()
        .map(|polygon| {
            let mut points = polygon.into_points();
            let first = points[0];
            points.push(first);
            Polyline::new(points)
        })
        .collect()
}
