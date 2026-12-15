//! `FillRectilinear.cpp:3048-3162,3344-3384`: Grid multiline mode0.
mod rows;

use super::{
    multiline::MultilineFillParams,
    trapezoidal_tail::{finish, rotate_surface},
};
use crate::geometry::{BoundingBox, ClipperError, CoordinateScale, ExPolygon, Polyline};

pub(crate) struct SurfaceGeometry {
    pub(crate) layer_id: usize,
    pub(crate) thickness_layers: u16,
    pub(crate) smooth_factor: f64,
    pub(crate) resolution: f64,
    pub(crate) bounds: BoundingBox,
}

pub(crate) fn fill_surface(
    surface: &ExPolygon,
    params: MultilineFillParams,
    geometry: SurfaceGeometry,
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, ClipperError> {
    // FillRectilinear.cpp:3065/3070: promote the float direction before pi/4.
    let angle = f64::from(params.angle) + std::f64::consts::FRAC_PI_4;
    let center = geometry.bounds.center();
    let rotated = rotate_surface(surface, -angle, center)?;
    let cover =
        BoundingBox::from_polygon(rotated.contour()).ok_or(ClipperError::CoordinateOutOfRange)?;
    let infill_layer = if geometry.thickness_layers > 0 {
        geometry.layer_id / usize::from(geometry.thickness_layers)
    } else {
        geometry.layer_id
    };
    let row_direction = if infill_layer % 2 == 1 {
        [0.0, 1.0]
    } else {
        [1.0, 0.0]
    };
    let lines = rows::generate(params, geometry.bounds, cover, infill_layer, scale);
    finish(
        rotated,
        lines,
        (params, geometry.smooth_factor, geometry.resolution),
        (angle, row_direction, center),
        scale,
    )
}
