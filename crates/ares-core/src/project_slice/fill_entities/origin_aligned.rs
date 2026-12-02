use crate::{
    SliceError,
    geometry::{BoundingBox, ExPolygon, JoinType, Point, Polyline, offset_expolygon},
    project_slice::prepare_infill::external_surfaces::LayerBodyBounds,
};

/// `Fill::fill_surface` (`FillBase.cpp:131–147`): offset in object space,
/// generate around the selected box center, then return to object space.
pub(super) fn fill_surface(
    expolygon: &ExPolygon,
    body_bounds: LayerBodyBounds<'_>,
    delta: f32,
    polylines: &mut Vec<Polyline>,
    mut generate: impl FnMut(&ExPolygon, &mut Vec<Polyline>) -> Result<(), SliceError>,
) -> Result<(), SliceError> {
    let zero = Point::new(0, 0);
    // PrintObject::bounding_box is symmetric, so only its zero center matters here.
    let center = body_bounds
        .for_surface(expolygon, BoundingBox::new(zero, zero))?
        .center();
    let components =
        offset_expolygon(expolygon, delta, JoinType::Miter, 3.0).map_err(super::geometry_error)?;
    let first = polylines.len();
    for component in components {
        let component = if center == zero {
            component
        } else {
            move_to_origin(component, center)
        };
        generate(&component, polylines)?;
    }
    if center != zero {
        for polyline in &mut polylines[first..] {
            for point in polyline.points_mut() {
                *point = Point::new(point.x() + center.x(), point.y() + center.y());
            }
        }
    }
    Ok(())
}

fn move_to_origin(component: ExPolygon, center: Point) -> ExPolygon {
    let (mut contour, mut holes) = component.into_parts();
    for polygon in std::iter::once(&mut contour).chain(&mut holes) {
        for point in polygon.points_mut() {
            *point = Point::new(point.x() - center.x(), point.y() - center.y());
        }
    }
    ExPolygon::new(contour, holes)
}
