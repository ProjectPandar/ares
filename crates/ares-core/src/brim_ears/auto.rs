//! `GLGizmoBrimEars::auto_generate` (`GLGizmoBrimEars.cpp:1015-1039`).

use super::geometry::{self, SCALING_FACTOR};
use super::{BrimEarEntry, BrimEarExPolygon, BrimPoint};
use crate::geometry::ExPolygon;
use crate::{Point3d, SliceError, Transform3d};

const EPSILON: f32 = 1e-4;

/// Auto-generation input dimensions (`GLGizmoBrimEars.cpp:1015-1039`).
#[derive(Clone, Copy, Debug)]
pub struct BrimEarsAutoGenerate {
    pub new_point_head_radius: f32,
    pub max_angle: f32,
    pub detection_radius: f32,
}

fn transform(rows: [[f64; 4]; 4]) -> Transform3d {
    Transform3d::from_rows(rows)
}

pub(super) fn generated_normal(transform: Transform3d) -> Result<[f32; 3], SliceError> {
    let inverse = transform
        .without_translation()
        .try_inverse_affine()
        .ok_or_else(|| {
            SliceError::InvalidInput("brim ears instance transform is singular".into())
        })?;
    let normal = inverse.transform_point(Point3d::new(0.0, 0.0, 1.0));
    Ok([normal.x as f32, normal.y as f32, normal.z as f32])
}

fn area_points(
    expolygon: &ExPolygon,
    inverse: Transform3d,
    settings: BrimEarsAutoGenerate,
) -> Vec<BrimPoint> {
    let mut out_poly = expolygon.contour().clone();
    let out_points = geometry::generate_points(
        &mut out_poly,
        settings.detection_radius,
        settings.max_angle,
        true,
    );
    let mut holes = expolygon.holes().to_vec();
    for hole in &mut holes {
        hole.reverse();
    }
    let mut points = out_points;
    for hole in &mut holes {
        points.extend(geometry::generate_points(
            hole,
            settings.detection_radius,
            settings.max_angle,
            false,
        ));
    }
    points
        .into_iter()
        .map(|point| {
            let world = Point3d::new(
                f64::from((point.x() as f64 * SCALING_FACTOR) as f32),
                f64::from((point.y() as f64 * SCALING_FACTOR) as f32),
                -0.0001,
            );
            let object = inverse.transform_point(world);
            BrimPoint {
                position: [object.x as f32, object.y as f32, object.z as f32],
                head_front_radius: settings.new_point_head_radius,
            }
        })
        .collect()
}

pub(super) fn append_generated(
    entries: &mut Vec<BrimEarEntry>,
    generated: impl IntoIterator<Item = (BrimPoint, [f32; 3])>,
) -> bool {
    let mut added = false;
    for (point, normal) in generated {
        let duplicate = entries.iter().any(|entry| {
            entry.point.position == point.position
                && (entry.point.head_front_radius - point.head_front_radius).abs() < EPSILON
        });
        if duplicate {
            continue;
        }
        entries.push(BrimEarEntry {
            point,
            selected: false,
            normal,
            is_error: false,
        });
        added = true;
    }
    added
}

pub(super) fn auto_generate_area(
    expolygon: &ExPolygon,
    transform: Transform3d,
    normal: [f32; 3],
    settings: BrimEarsAutoGenerate,
) -> Result<Vec<(BrimPoint, [f32; 3])>, SliceError> {
    let inverse = transform.try_inverse_affine().ok_or_else(|| {
        SliceError::InvalidInput("brim ears instance transform is singular".into())
    })?;
    Ok(area_points(expolygon, inverse, settings)
        .into_iter()
        .map(|point| (point, normal))
        .collect())
}

/// `GLGizmoBrimEars::auto_generate` over a first layer: keeps existing points,
/// generates the contour then reversed holes per `ExPolygon`, rejects
/// duplicates, and validates once at the end.
pub fn auto_generate(
    points: &[BrimPoint],
    first_layer: &[BrimEarExPolygon],
    instance_transform: [[f64; 4]; 4],
    settings: BrimEarsAutoGenerate,
) -> Result<Vec<BrimEarEntry>, SliceError> {
    let transform = transform(instance_transform);
    let normal = generated_normal(transform)?;
    let polygons = first_layer
        .iter()
        .cloned()
        .map(BrimEarExPolygon::into_geometry)
        .collect::<Vec<_>>();
    let mut entries = points
        .iter()
        .map(|&point| BrimEarEntry {
            point,
            selected: false,
            normal: [0.0, 0.0, 1.0],
            is_error: false,
        })
        .collect::<Vec<_>>();
    for polygon in &polygons {
        let generated = auto_generate_area(polygon, transform, normal, settings)?;
        append_generated(&mut entries, generated);
    }
    let values = entries.iter().map(|entry| entry.point).collect::<Vec<_>>();
    let errors = geometry::find_single(&values, &polygons, transform)?;
    for (entry, error) in entries.iter_mut().zip(errors) {
        entry.is_error = error;
    }
    Ok(entries)
}
