//! `AvoidCrossingPerimeters::init_layer` containment gate, before lazy routing initialization.
use crate::geometry::{
    BoundingBox, ClipperError, CoordinateScale, ExPolygon, JoinType, Point, offset_expolygons,
};
use crate::project_slice::gcode_emit::motion::state::AvoidCrossingGeometry;

const MITER_LIMIT: f64 = 3.0;

/// `init_layer` safe zone (`AvoidCrossingPerimeters.cpp:1324-1327`): the
/// layer slices inset by external_perimeter_width × coeff, trying
/// 0.6/0.5/0.45 until non-empty.
pub(super) fn build(
    geometry: &AvoidCrossingGeometry<'_>,
    scale: CoordinateScale,
) -> Result<Vec<crate::geometry::ExPolygon>, ClipperError> {
    for coeff in [0.6_f32, 0.5, 0.45] {
        let Some(inset) = scale.checked_scale(f64::from(geometry.external_perimeter_width * coeff))
        else {
            continue;
        };
        let offset = offset_expolygons(
            &geometry
                .layer_slices
                .iter()
                .map(|expolygon| (*expolygon).clone())
                .collect::<Vec<_>>(),
            -(inset as f32),
            JoinType::Miter,
            MITER_LIMIT,
        )?;
        if !offset.is_empty() {
            return Ok(offset);
        }
    }
    Ok(Vec::new())
}

/// Both endpoints inside the contour (outside every hole) and no contour
/// edge crossing the segment.
pub(super) fn contains(start: Point, end: Point, expolygon: &ExPolygon) -> bool {
    // Upstream `any_expolygon_contains` (AvoidCrossingPerimeters.cpp:738-759):
    // both endpoints must be in the grid bbox and in the polygon bbox, the
    // start must be inside the polygon, and no edge may satisfy
    // `Geometry::segments_intersect` (first intersection visitor :114-141).
    let Some(bbox) = BoundingBox::from_expolygon(expolygon) else {
        return false;
    };
    if !bbox.contains(start) || !bbox.contains(end) {
        return false;
    }
    let contour = expolygon.contour();
    if !contour.contains(&start) {
        return false;
    }
    for hole in expolygon.holes() {
        if hole.contains(&start) {
            return false;
        }
    }
    let crossing = contour
        .lines()
        .into_iter()
        .chain(expolygon.holes().iter().flat_map(|hole| hole.lines()))
        .any(|edge| segments_intersect(edge.a, edge.b, start, end));
    !crossing
}

/// `Geometry::segments_intersect` (Geometry.hpp:134-184) — shared by the
/// containment gate and the router's simplification predicate. Integer sign
/// products include the endpoint-contact and collinear-overlap branches;
/// collinear segments overlap when their projections on the longer axis do.
pub(super) fn segments_intersect(a: Point, b: Point, c: Point, d: Point) -> bool {
    let sides = |a: Point, b: Point, c: Point, d: Point| {
        let cross_sign = |point: Point| {
            let dx = i128::from(b.x()) - i128::from(a.x());
            let dy = i128::from(b.y()) - i128::from(a.y());
            let px = i128::from(point.x()) - i128::from(a.x());
            let py = i128::from(point.y()) - i128::from(a.y());
            (dx * py - dy * px).signum()
        };
        (cross_sign(c), cross_sign(d))
    };
    let first = sides(a, b, c, d);
    let second = sides(c, d, a, b);
    let test_first = first.0 * first.1;
    let test_second = second.0 * second.1;
    if test_first > 0 || test_second > 0 {
        return false;
    }
    if test_first != 0 || test_second != 0 {
        return true;
    }
    if first != (0, 0) {
        return false;
    }
    let axis = if (b.x() - a.x()).abs() > (b.y() - a.y()).abs() {
        Point::x
    } else {
        Point::y
    };
    let (i, j) = (axis(a).min(axis(b)), axis(a).max(axis(b)));
    let (k, l) = (axis(c).min(axis(d)), axis(c).max(axis(d)));
    (i..=j).contains(&k) || (k..=l).contains(&i)
}
