//! Print.cpp:932-979,1598-1624: by-layer wrapping-region hull admission.
use crate::{
    Point3d, Project, ProjectInstance, ProjectObject, ProjectSettings, ProjectVolumeType,
    SliceError,
    geometry::{CoordinateScale, Point, Polygon, convex_hull, intersection_polygons_paths},
};

pub(super) fn area(
    project: &Project,
    settings: &ProjectSettings,
    scale: CoordinateScale,
) -> Result<Polygon, SliceError> {
    let origin = project.plate_origin();
    Ok(Polygon::new(
        settings
            .printer
            .gcode
            .wrapping_exclude_area
            .0
            .iter()
            .map(|p| point(scale, p.x + origin.0, p.y + origin.1))
            .collect::<Result<Vec<_>, _>>()?,
    ))
}

pub(super) fn instance_hulls(
    object: &ProjectObject,
    instance: &ProjectInstance,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, SliceError> {
    let instance_offset = instance
        .transform()
        .transform_point(Point3d::new(0.0, 0.0, 0.0));
    let instance_shift = point(scale, instance_offset.x, instance_offset.y)?;
    let mut hulls = Vec::new();
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let matrix = instance
            .transform()
            .without_translation()
            .then(volume.transform());
        let offset = matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let volume_shift = point(scale, offset.x, offset.y)?;
        let linear = matrix.without_translation();
        // Model.cpp:2625-2644 scales the linear projection of Vec3f vertices
        // before translating the hull; Print.cpp:960 then adds the instance shift.
        let points = volume
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| {
                let transformed = linear.transform_point(Point3d::new(
                    f64::from(vertex.x as f32),
                    f64::from(vertex.y as f32),
                    f64::from(vertex.z as f32),
                ));
                point(scale, transformed.x, transformed.y)
            })
            .collect::<Result<Vec<_>, _>>()?;
        hulls.push(Polygon::new(
            convex_hull(&points)
                .into_iter()
                .map(|p| {
                    Point::new(
                        p.x() + volume_shift.x() + instance_shift.x(),
                        p.y() + volume_shift.y() + instance_shift.y(),
                    )
                })
                .collect(),
        ));
    }
    Ok(hulls)
}

pub(super) fn intersects(left: &[Polygon], right: &[Polygon]) -> Result<bool, SliceError> {
    if left.is_empty() || right.is_empty() {
        return Ok(false);
    }
    let intersection = intersection_polygons_paths(left, right)
        .map_err(|_| SliceError::InvalidInput("wrapping region intersection failed".into()))?;
    Ok(!intersection.is_empty())
}

fn point(scale: CoordinateScale, x: f64, y: f64) -> Result<Point, SliceError> {
    let coordinate = |value| {
        scale.checked_scale(value).ok_or_else(|| {
            SliceError::InvalidInput("wrapping region coordinate out of range".into())
        })
    };
    Ok(Point::new(coordinate(x)?, coordinate(y)?))
}
