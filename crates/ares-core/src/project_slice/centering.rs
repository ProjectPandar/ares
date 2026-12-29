//! Model.cpp1586-1599 / PrintObject.cpp93-130: one coordinate frame per group.
use crate::{
    ProjectObject, SliceError, Transform3d,
    geometry::{CoordinateScale, Point},
    project::effective_config::types::ResolvedPrintObjectConfig,
};

use super::belt::BeltSlice;
mod rotation;
pub(in crate::project_slice) use rotation::rotation_diff_z;

fn center_unscaled(
    source: &ProjectObject,
    group: &ResolvedPrintObjectConfig,
) -> Result<[f64; 2], SliceError> {
    let mut center = super::raw_intersections::raw_center_unscaled(source)?;
    let original = source
        .instances()
        .first()
        .expect("resolved source has an instance")
        .transform();
    let member = source.instances()[*group
        .instance_indices
        .first()
        .expect("print group has an instance")]
    .transform();
    let angle = rotation::rotation_diff_z(original, member);
    if angle.abs() > 1e-4 {
        let (s, c) = angle.sin_cos();
        center = [c * center[0] - s * center[1], s * center[0] + c * center[1]];
    }
    Ok(center)
}

pub(super) fn center(
    source: &ProjectObject,
    group: &ResolvedPrintObjectConfig,
    scale: CoordinateScale,
) -> Result<Point, SliceError> {
    let center = center_unscaled(source, group)?;
    Ok(Point::new(
        scale
            .checked_scale(center[0])
            .ok_or_else(super::raw_intersections::coordinate_error)?,
        scale
            .checked_scale(center[1])
            .ok_or_else(super::raw_intersections::coordinate_error)?,
    ))
}

pub(crate) fn same_center(
    source: &ProjectObject,
    group: &ResolvedPrintObjectConfig,
    other_source: &ProjectObject,
    other_group: &ResolvedPrintObjectConfig,
) -> bool {
    let (Ok(first), Ok(second)) = (
        center_unscaled(source, group),
        center_unscaled(other_source, other_group),
    ) else {
        return false;
    };
    first == second
}

pub(super) fn sliced_frame(
    source: &ProjectObject,
    group: &ResolvedPrintObjectConfig,
    belt_slice: Option<&BeltSlice>,
    scale: CoordinateScale,
) -> Result<(Transform3d, Point), SliceError> {
    if let Some(slice) = belt_slice {
        return Ok((slice.centered_transform, Point::new(0, 0)));
    }
    Ok((
        group.transform.without_xy_translation(),
        center(source, group, scale)?,
    ))
}
