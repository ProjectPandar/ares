//! `ExtrusionEntity.cpp::polygons_covered_by_spacing` in slice coordinates.

use super::support_material::{SupportExtrusionEntity, SupportExtrusionPath};
use crate::{
    ExtrusionRole,
    geometry::{ClipperError, CoordinateScale, JoinType, Point, Polygon, offset_open_paths},
};

pub(super) fn spacing(width: f32, height: f32, role: ExtrusionRole) -> f32 {
    if role.is_bridge() {
        (f64::from(width) + 0.05) as f32
    } else {
        width - height * (1.0 - std::f64::consts::FRAC_PI_4) as f32
    }
}

pub(super) fn covered_by_spacing(
    points: impl IntoIterator<Item = Point>,
    spacing: f32,
    epsilon: f32,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, ClipperError> {
    let spacing = (f64::from(spacing) / scale.factor()) as i64;
    offset_open_paths(
        &[Polygon::new(points.into_iter().collect())],
        0.5 * spacing as f32 + epsilon,
        JoinType::Square,
        0.0,
    )
}

pub(super) fn support_by_spacing(
    fills: &[SupportExtrusionEntity],
    epsilon: f32,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, ClipperError> {
    let mut polygons = Vec::new();
    append_support(&mut polygons, fills, epsilon, scale)?;
    Ok(polygons)
}

fn append_support(
    output: &mut Vec<Polygon>,
    fills: &[SupportExtrusionEntity],
    epsilon: f32,
    scale: CoordinateScale,
) -> Result<(), ClipperError> {
    for entity in fills {
        match entity {
            SupportExtrusionEntity::Path(path) | SupportExtrusionEntity::Loop(path) => {
                append_path(output, path, epsilon, scale)?;
            }
            SupportExtrusionEntity::MultiPath(paths) => {
                for path in paths {
                    append_path(output, path, epsilon, scale)?;
                }
            }
            SupportExtrusionEntity::NoSort(entities) => {
                append_support(output, entities, epsilon, scale)?;
            }
        }
    }
    Ok(())
}

fn append_path(
    output: &mut Vec<Polygon>,
    path: &SupportExtrusionPath,
    epsilon: f32,
    scale: CoordinateScale,
) -> Result<(), ClipperError> {
    let points = path
        .polyline
        .points
        .iter()
        .map(|point| Point::new(point.x, point.y));
    output.extend(covered_by_spacing(
        points,
        spacing(path.width, path.height, path.role),
        epsilon,
        scale,
    )?);
    Ok(())
}
