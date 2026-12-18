use crate::geometry::{
    ClipperError, CoordinateScale, JoinType, Line, Polygon, Polyline, intersection_open_polylines,
    intersection_polygons_paths, offset_paths,
};

use super::anchored_polygon::{BridgeSampling, construct_anchored_polygon};

#[derive(Debug, PartialEq)]
pub(in crate::project_slice) struct CandidateAnchoredBridge {
    pub(in crate::project_slice) boundary_lines: Vec<Line>,
    pub(in crate::project_slice) bridging_area: Vec<Polygon>,
}

pub(in crate::project_slice) fn construct_candidate_anchored_bridge(
    area_to_be_bridge: &[Polygon],
    mut boundary_polylines: Vec<Polyline>,
    (anchors, precomputed_anchor_lines): (&[Polyline], &[Line]),
    lightning_area: &[Polygon],
    (sampling, bridging_angle, scale): (BridgeSampling, f64, CoordinateScale),
) -> Result<CandidateAnchoredBridge, ClipperError> {
    let lines = if !lightning_area.is_empty()
        && !intersection_polygons_paths(area_to_be_bridge, lightning_area)?.is_empty()
    {
        boundary_polylines.extend_from_slice(anchors);
        let delta = (10.0_f64 / scale.factor()) as f32;
        let expanded_area = offset_paths(area_to_be_bridge, delta, JoinType::Miter, 3.0)?;
        let clipped = intersection_open_polylines(&boundary_polylines, &expanded_area)?;
        to_lines(&clipped)
    } else {
        let boundary_line_count: usize = boundary_polylines
            .iter()
            .filter(|polyline| polyline.points().len() > 1)
            .map(|polyline| polyline.points().len() - 1)
            .sum();
        let mut lines = Vec::with_capacity(boundary_line_count + precomputed_anchor_lines.len());
        append_lines(&mut lines, &boundary_polylines);
        lines.extend_from_slice(precomputed_anchor_lines);
        lines
    };

    let bridging_area =
        construct_anchored_polygon(area_to_be_bridge, &lines, bridging_angle, sampling, 0)?;
    Ok(CandidateAnchoredBridge {
        boundary_lines: lines,
        bridging_area,
    })
}

pub(in crate::project_slice) fn to_lines(polylines: &[Polyline]) -> Vec<Line> {
    let line_count = polylines
        .iter()
        .filter(|polyline| polyline.points().len() > 1)
        .map(|polyline| polyline.points().len() - 1)
        .sum();
    let mut lines = Vec::with_capacity(line_count);
    append_lines(&mut lines, polylines);
    lines
}

fn append_lines(lines: &mut Vec<Line>, polylines: &[Polyline]) {
    for polyline in polylines {
        lines.extend(
            polyline
                .points()
                .windows(2)
                .map(|points| Line::new(points[0], points[1])),
        );
    }
}
