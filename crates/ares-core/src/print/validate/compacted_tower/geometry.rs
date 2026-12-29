//! Shared compacted-tower keep-out geometry (`Print.cpp:1245–1368`).

use super::EPSILON;
use crate::{
    Point3d, Project, ProjectObject, ProjectSettings, ProjectVolumeType, SliceError, Transform3d,
    geometry::{
        ClipperError, CoordinateScale, JoinType, Point, Polygon, convex_hull,
        intersection_polygons_paths, offset_paths,
    },
};

const NOZZLE_DIAMETER: f64 = 4.0; // Print.hpp: MAX_OUTER_NOZZLE_DIAMETER

pub(super) struct Zone {
    pub(super) hull: Polygon,
    pub(super) body_radius: f64,
    tower_y: (i64, i64),
    rod_margin: i64,
    nozzle_half: f64,
    body_half: f64,
    grown_nozzle: Vec<Polygon>,
    grown_body: Vec<Polygon>,
    nozzle_height: f64,
    far_rod: f64,
    far_lid: f64,
}

pub(super) fn tower_xy(project: &Project, settings: &ProjectSettings) -> (f64, f64) {
    let plate = &settings.project.print;
    let index = project.current_plate_index();
    let (ox, oy) = project.plate_origin();
    let x = plate
        .wipe_tower_x
        .0
        .get(index)
        .unwrap_or(&plate.wipe_tower_x.0[0])
        .0
        + ox;
    let y = plate
        .wipe_tower_y
        .0
        .get(index)
        .unwrap_or(&plate.wipe_tower_y.0[0])
        .0
        + oy;
    (x, y)
}

pub(super) fn zone(
    settings: &ProjectSettings,
    scale: CoordinateScale,
    mut hull: Polygon,
) -> Result<Option<Zone>, SliceError> {
    if hull.points().is_empty() {
        return Ok(None);
    }
    let spiral = settings
        .project
        .gcode
        .z_hop
        .0
        .iter()
        .zip(&settings.printer.gcode.travel_slope.0)
        .filter_map(|(lift, slope)| {
            let lift = lift.0.min(5.0);
            (lift >= EPSILON && slope.0 >= EPSILON)
                .then(|| 2.0 * lift / (2.0 * std::f64::consts::PI * slope.0.atan()))
        })
        .fold(0.0, f64::max);
    if spiral > EPSILON {
        let grown = round_offset(&hull, spiral, scale)?;
        if !grown.is_empty() {
            let points: Vec<Point> = grown
                .iter()
                .flat_map(|polygon| polygon.points().iter().copied())
                .collect();
            hull = Polygon::new(convex_hull(&points));
        }
    }

    let printer = &settings.printer.remaining;
    let rod_margin = scaled(scale, printer.extruder_clearance_dist_to_rod.0 * 0.5, true)?;
    let tower_y = y_band(&hull, rod_margin);
    let nozzle_half = half_clearance(NOZZLE_DIAMETER);
    let body_half = half_clearance(printer.extruder_clearance_radius.0);
    let grown_nozzle = round_offset(&hull, nozzle_half, scale)?;
    let grown_body = round_offset(&hull, body_half, scale)?;
    Ok(Some(Zone {
        hull,
        body_radius: printer.extruder_clearance_radius.0,
        tower_y,
        rod_margin,
        nozzle_half,
        body_half,
        grown_nozzle,
        grown_body,
        nozzle_height: printer.nozzle_height.0,
        far_rod: printer.extruder_clearance_height_to_rod.0,
        far_lid: printer.extruder_clearance_height_to_lid.0,
    }))
}

pub(super) struct Clearance {
    pub(super) allowed_rise: f64,
    pub(super) near_nozzle: bool,
    pub(super) near_body: bool,
}

pub(super) fn clearance(
    zone: &Zone,
    instance: &Polygon,
    rise: f64,
    scale: CoordinateScale,
) -> Result<Clearance, SliceError> {
    let (min_y, max_y) = y_band(instance, zone.rod_margin);
    let far = if max_y.min(zone.tower_y.1) > min_y.max(zone.tower_y.0) {
        zone.far_rod
    } else {
        zone.far_lid
    };
    let near_nozzle = overlaps(
        &zone.grown_nozzle,
        &round_offset(instance, zone.nozzle_half, scale)?,
    )?;
    let near_body = rise > zone.nozzle_height + EPSILON
        && overlaps(
            &zone.grown_body,
            &round_offset(instance, zone.body_half, scale)?,
        )?;
    let allowed_rise = if near_nozzle {
        0.0
    } else if near_body {
        far.min(zone.nozzle_height)
    } else {
        far
    };
    Ok(Clearance {
        allowed_rise,
        near_nozzle,
        near_body,
    })
}

pub(super) fn object_top(
    object: &ProjectObject,
    scale: CoordinateScale,
) -> Result<f64, SliceError> {
    let transform = object.instances()[0].transform();
    let top = model_part_vertices(object, transform)
        .map(|(matrix, vertex)| matrix.transform_point(vertex).z)
        .reduce(f64::max)
        .unwrap_or(0.0);
    Ok(scale.unscale(scaled(scale, top, false)?))
}

pub(super) fn instance_hull(
    object: &ProjectObject,
    transform: Transform3d,
    scale: CoordinateScale,
) -> Result<Polygon, SliceError> {
    let origin = Point3d::new(0.0, 0.0, 0.0);
    let shift = transform.transform_point(origin);
    let sx = scaled(scale, shift.x, false)?;
    let sy = scaled(scale, shift.y, false)?;
    // ModelVolume scales the linear projection before adding the volume offset.
    // PrintInstance then adds its XY shift without the centering offset.
    let points = model_part_vertices(object, transform.without_translation())
        .map(|(matrix, vertex)| {
            let shift = matrix.transform_point(origin);
            let point = matrix.without_translation().transform_point(vertex);
            let x = scaled(scale, point.x, false)? + scaled(scale, shift.x, false)? + sx;
            let y = scaled(scale, point.y, false)? + scaled(scale, shift.y, false)? + sy;
            Ok(Point::new(x, y))
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    Ok(Polygon::new(convex_hull(&points)))
}

fn model_part_vertices(
    object: &ProjectObject,
    transform: Transform3d,
) -> impl Iterator<Item = (Transform3d, Point3d)> + '_ {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(move |volume| {
            let matrix = transform.then(volume.transform());
            volume.mesh().vertices().iter().map(move |vertex| {
                (
                    matrix,
                    Point3d::new(
                        f64::from(vertex.x as f32),
                        f64::from(vertex.y as f32),
                        f64::from(vertex.z as f32),
                    ),
                )
            })
        })
}

pub(super) fn scaled(scale: CoordinateScale, mm: f64, round: bool) -> Result<i64, SliceError> {
    if round {
        scale.checked_scale_rounded(mm)
    } else {
        scale.checked_scale(mm)
    }
    .ok_or_else(|| {
        SliceError::InvalidInput("compacted tower clearance coordinate out of range".into())
    })
}

fn y_band(hull: &Polygon, margin: i64) -> (i64, i64) {
    hull.points()
        .iter()
        .fold((i64::MAX, i64::MIN), |(lo, hi), point| {
            (lo.min(point.y() - margin), hi.max(point.y() + margin))
        })
}

fn half_clearance(distance: f64) -> f64 {
    0.5 * (distance - 0.2)
}

fn round_offset(
    hull: &Polygon,
    mm: f64,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, SliceError> {
    offset_paths(
        std::slice::from_ref(hull),
        scale.scaled_delta(mm) as f32,
        JoinType::Round,
        scale.scaled_delta(0.1),
    )
    .map_err(clip_error)
}

fn overlaps(a: &[Polygon], b: &[Polygon]) -> Result<bool, SliceError> {
    intersection_polygons_paths(a, b)
        .map(|polygons| !polygons.is_empty())
        .map_err(clip_error)
}

fn clip_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("compacted tower clearance: {error:?}"))
}
