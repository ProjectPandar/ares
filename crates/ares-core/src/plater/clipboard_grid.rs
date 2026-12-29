//! Clipboard placement bounds and the empty-cell grid (`PartPlate.cpp:5255-5328`,
//! `GLCanvas3D.cpp:6240-6304`).

use super::PlaterSession;
use super::arrange_job::convex_hull_2d;
use super::clone_sort::sort_cells_by_distance;
use super::eigen::{rotation_transform, scale_transform, translation_transform};
use super::transformation;
use crate::arrangement::SCALING_FACTOR;
use crate::geometry::{Point, Polygon};
use crate::project::plate_bounds::{self, BoundingBox, SCENE_EPSILON};
use crate::project_slice::bed_open_edge::{infinite_axis_edge, open_edge};

pub(super) type BBox = ([f64; 3], [f64; 3]);

/// `BuildVolume::BedEpsilon` (`BuildVolume.hpp:121`): `3 * EPSILON`.
const BED_EPSILON: f64 = 3.0 * SCENE_EPSILON;

/// `scale_(value)` before its `Point` constructor rounds it.
fn scale_value(value: f64) -> f64 {
    value / SCALING_FACTOR
}

/// `scale_(value)` truncated to a scaled point coordinate.
fn scaled(value: f64) -> i64 {
    scale_value(value) as i64
}

/// The current plate's build volume (`PartPlate::get_build_volume`, `PartPlate.cpp:5255-5273`).
pub(super) fn build_volume(session: &PlaterSession) -> BoundingBox {
    session
        .plates
        .plate_box(session.plates.plate_origin(session.current_plate))
}

/// The centre of a build box.
pub(super) fn center(build_volume: &BoundingBox) -> [f64; 3] {
    std::array::from_fn(|axis| 0.5 * (build_volume.0[axis] + build_volume.1[axis]))
}

/// `PartPlate::intersects` (`PartPlate.cpp:5317-5328`): the raw plate shape box at the
/// plate origin widened by `BedEpsilon`, with an open bottom and strict edges.
pub(super) fn intersects(session: &PlaterSession, bbox: &BBox) -> bool {
    let (shape_min, shape_max) = plate_bounds::shape(session.project.settings());
    let origin = session.plates.plate_origin(session.current_plate);
    let mut min = [
        shape_min[0] + origin[0] - BED_EPSILON,
        shape_min[1] + origin[1] - BED_EPSILON,
        -1e10,
    ];
    let mut max = [
        shape_max[0] + origin[0] + BED_EPSILON,
        shape_max[1] + origin[1] + BED_EPSILON,
        1e3,
    ];
    let edge = (!session.plates.is_command_line())
        .then(|| infinite_axis_edge(&session.project.settings().printer.remaining))
        .flatten();
    {
        let mut xy_min = [min[0], min[1]];
        let mut xy_max = [max[0], max[1]];
        open_edge(&mut xy_min, &mut xy_max, edge);
        min[..2].copy_from_slice(&xy_min);
        max[..2].copy_from_slice(&xy_max);
    }
    plate_bounds::intersects((min, max), bbox)
}

/// `GLCanvas3D::get_nearest_empty_cell` (`GLCanvas3D.cpp:6295-6304`).
pub(super) fn nearest_empty_cell(
    session: &PlaterSession,
    build_volume: &BoundingBox,
    start_point: [f32; 2],
    step: [f32; 2],
) -> [f32; 2] {
    let cells = empty_cells(session, build_volume, start_point, step);
    if let Some(cell) = cells.first() {
        return *cell;
    }
    let (shape_min, shape_max) = plate_bounds::shape(session.project.settings());
    let offset = 0.05 * (shape_max[0] - shape_min[0]).max(shape_max[1] - shape_min[1]);
    [
        (f64::from(start_point[0]) + offset) as f32,
        (f64::from(start_point[1]) + offset) as f32,
    ]
}

/// `GLCanvas3D::get_empty_cells` (`GLCanvas3D.cpp:6240-6293`).
fn empty_cells(
    session: &PlaterSession,
    build_volume: &BoundingBox,
    start_point: [f32; 2],
    step: [f32; 2],
) -> Vec<[f32; 2]> {
    // Upstream types: (float - double) / float casts from double with int(),
    // and the loop limit is double - float / 2 compared with a float.
    let min_x = start_point[0]
        - step[0]
            * ((f64::from(start_point[0]) - build_volume.0[0]) / f64::from(step[0])) as i32 as f32;
    let min_y = start_point[1]
        - step[1]
            * ((f64::from(start_point[1]) - build_volume.0[1]) / f64::from(step[1])) as i32 as f32;
    let columns: Vec<f32> = std::iter::successors(Some(min_x), |x| Some(x + step[0]))
        .take_while(|x| f64::from(*x) < build_volume.1[0] - f64::from(step[0] / 2.0))
        .collect();
    let rows: Vec<f32> = std::iter::successors(Some(min_y), |y| Some(y + step[1]))
        .take_while(|y| f64::from(*y) < build_volume.1[1] - f64::from(step[1] / 2.0))
        .collect();
    let mut cells = Vec::with_capacity(columns.len() * rows.len());
    for x in &columns {
        for y in &rows {
            cells.push([*x, *y]);
        }
    }
    let mut retained = Vec::new();
    for object in session.project.objects() {
        let Some(first_instance) = object.instances().first() else {
            continue;
        };
        let first = first_instance.transform();
        let rotation = transformation::rotation(first);
        let scaling = transformation::scaling_factor(first);
        let mirror = transformation::mirror(first);
        let offset = transformation::get_offset(first);
        let frame = translation_transform([0.0, 0.0, offset[2]])
            .then(rotation_transform(rotation))
            .then(scale_transform(std::array::from_fn(|axis| {
                scaling[axis] * mirror[axis]
            })));
        let hull = convex_hull_2d(object, frame);
        if hull.points().is_empty() {
            continue;
        }
        let rotation_z0 = rotation[2];
        for instance in object.instances() {
            let transform = instance.transform();
            let instance_offset = transformation::get_offset(transform);
            let angle = wrap_angle(transformation::rotation(transform)[2] - rotation_z0);
            let (sin, cos) = angle.sin_cos();
            let tx = scale_value(instance_offset[0]);
            let ty = scale_value(instance_offset[1]);
            let transformed = Polygon::new(
                hull.points()
                    .iter()
                    .map(|point| {
                        let x = point.x() as f64;
                        let y = point.y() as f64;
                        Point::new(
                            (cos * x - sin * y + tx).round() as i64,
                            (sin * x + cos * y + ty).round() as i64,
                        )
                    })
                    .collect(),
            );
            retain_outside_cells(&mut retained, &transformed, &cells);
        }
    }
    let start = if start_point[0] < 0.0 && start_point[1] < 0.0 {
        let center = center(build_volume);
        [center[0] as f32, center[1] as f32]
    } else {
        start_point
    };
    sort_cells_by_distance(&mut retained, start);
    retained
}

/// `Transformation::set_rotation(Z, angle)` wraps the angle into `[0, 2π]`.
fn wrap_angle(angle: f64) -> f64 {
    use std::f64::consts::TAU;
    let mut angle = angle.rem_euclid(TAU);
    if (angle - TAU).abs() < 1e-4 {
        angle = 0.0;
    }
    angle
}

fn retain_outside_cells(retained: &mut Vec<[f32; 2]>, hull: &Polygon, cells: &[[f32; 2]]) {
    for cell in cells {
        let point = Point::new(scaled(f64::from(cell[0])), scaled(f64::from(cell[1])));
        if !hull.contains(&point) {
            retained.push(*cell);
        }
    }
}
