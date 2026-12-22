//! `physical_tilt` (`BeltTransform.hpp:70-86`) and `project_bed_material_keepouts`
//! (`PrintConfig.cpp:14089-14109`).

use super::{BedExcludeRegion, scaled_point};
use crate::geometry::{CoordinateScale, Polygon};
use crate::{BeltRotationAxis, DynamicPrintConfig};

fn physical_tilt(axis: BeltRotationAxis, angle_deg: f64) -> (f64, f64) {
    let magnitude = angle_deg.abs();
    match axis {
        BeltRotationAxis::X => (magnitude, 0.0),
        BeltRotationAxis::Y => (0.0, magnitude),
        _ => (0.0, 0.0),
    }
}

pub(super) fn project_material_keepouts(
    regions: &mut [BedExcludeRegion],
    config: &DynamicPrintConfig,
    scale: CoordinateScale,
) {
    if !config.option("belt_printer").bool() {
        return;
    }
    let axis = match config.option("belt_slice_rotation").key() {
        "x" => BeltRotationAxis::X,
        "y" => BeltRotationAxis::Y,
        _ => BeltRotationAxis::None,
    };
    let angle = config.option("belt_slice_rotation_angle").float();
    let (tilt_x, tilt_y) = physical_tilt(axis, angle);
    let cos_x = tilt_x.to_radians().cos();
    let cos_y = tilt_y.to_radians().cos();
    let factor = scale.factor();
    for region in regions
        .iter_mut()
        .filter(|region| !region.is_collision_volume())
    {
        let points = region
            .polygon
            .points()
            .iter()
            .map(|point| {
                scaled_point(
                    point.x() as f64 * factor * cos_y,
                    point.y() as f64 * factor * cos_x,
                    scale,
                )
            })
            .collect();
        region.polygon = Polygon::new(points);
    }
}
