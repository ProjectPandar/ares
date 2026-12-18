//! `SeamPlacer.cpp:1083-1092`: previous-layer support and overhang distances
//! sharing a single `LineDistanceTree` build and nearest-line query per candidate.
use super::super::LayerPlan;
use crate::geometry::{CoordinateScale, ExPolygon, Line, LineDistanceTree};

pub(super) fn populate_previous_layer_distances(
    previous: &[ExPolygon],
    layer: &mut LayerPlan,
    layer_height: f64,
    scale: CoordinateScale,
) {
    let candidate_count = layer.candidates.points.len();
    if candidate_count == 0 {
        layer.unsupported_distances = Some(Vec::new());
        return;
    }
    // ExPolygon.hpp:175-193 / Line.hpp:251: contour then holes, preserving line order.
    let lines: Vec<_> = previous
        .iter()
        .flat_map(|slice| std::iter::once(slice.contour()).chain(slice.holes()))
        .flat_map(|polygon| {
            let points = polygon.points();
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .take(points.len())
                .map(|(&a, &b)| Line::new(a, b))
        })
        .collect();
    let tree = LineDistanceTree::new(&lines);
    // SeamPlacer.hpp:122 uses a float angle; tan(float) rounds before
    // multiplication by Layer::height (double).
    let threshold = 45.0_f32 * std::f32::consts::PI / 180.0;
    let threshold_tangent = f64::from(f64::from(threshold).tan() as f32);
    let factor = scale.factor();
    let mut unsupported = Vec::with_capacity(candidate_count);
    for (index, candidate) in layer.candidates.points.iter().enumerate() {
        let query = [
            f64::from(candidate.position.x),
            f64::from(candidate.position.y),
        ];
        // AABBTreeLines.hpp:333-346 explicitly returns +infinity for no line.
        let distance = tree.nearest_mm(query, factor).map_or(f64::INFINITY, |hit| {
            hit.squared_distance.sqrt() * f64::from(tree.outside_mm(query, factor))
        });
        let flow_width = layer.candidates.perimeters[candidate.perimeter_index].flow_width;
        unsupported.push((distance + f64::from(0.4_f32 * flow_width)) as f32);
        let overhang =
            (distance + f64::from(0.65_f32 * flow_width) - threshold_tangent * layer_height) as f32;
        layer.overhangs[index] = overhang.max(0.0);
    }
    layer.unsupported_distances = Some(unsupported);
}
