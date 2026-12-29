//! Fresh-estimate and actual-extrusion clearance for a compacted tower
//! (`Print.cpp:1222–1478,1499–1584`).

mod actual;
mod geometry;

pub(crate) use actual::{ActualLayer, ActualTowerInput, validate_actual};

/// A compacted tower's keep-out hull for the plater arrange job (`Print.hpp:1630-1646`).
pub(crate) struct ArrangeZone {
    pub(crate) hull: Polygon,
    pub(crate) body_radius: f64,
}

/// Per-side padding of a bare tower outline (`Print.cpp:1224-1236`).
pub(crate) fn arrange_footprint_padding(settings: &crate::ProjectSettings, brim_width: f64) -> f64 {
    brim_width.max(0.0) + 2.0 * settings.project.print.nozzle_diameter.0[0].0
}

/// Grows a bare tower footprint into its arrange keep-out zone
/// (`Print.cpp:1246-1297`).
pub(crate) fn arrange_zone(
    settings: &crate::ProjectSettings,
    footprint: Polygon,
) -> Result<Option<ArrangeZone>, SliceError> {
    let Some(zone) = geometry::zone(settings, CoordinateScale::Normal, footprint)? else {
        return Ok(None);
    };
    Ok(Some(ArrangeZone {
        hull: zone.hull,
        body_radius: zone.body_radius,
    }))
}

use crate::{
    ObjectRef, Project, SliceError, WarningLink,
    geometry::{CoordinateScale, Point, Polygon},
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(super) const EPSILON: f64 = 1e-4;
pub(super) const MESSAGE: &str = "The relative position of the model and the prime tower does not meet the requirements of the \"No sparse layers\" feature. Please adjust their relative positions, lower the model height, or turn off \"No sparse layers\".";

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_index: u32,
    scale: CoordinateScale,
    (depth, brim): (f32, f32),
) -> Result<(), SliceError> {
    if f64::from(depth) < EPSILON {
        return Ok(());
    }
    let settings = &resolved.views.full;
    let tower = &settings.process.print;
    let plate = &settings.project.print;
    let (x, y) = geometry::tower_xy(project, settings);
    let width = if tower.wipe_tower_wall_type == crate::ProcessWipeTowerWallType::Rib {
        f64::from(depth)
    } else {
        tower.prime_tower_width.0
    };
    let padding = f64::from(brim).max(0.0) + 2.0 * plate.nozzle_diameter.0[0].0;
    let (sin, cos) = tower.wipe_tower_rotation_angle.0.to_radians().sin_cos();
    let hull = Polygon::new(
        [
            (-padding, -padding),
            (width + padding, -padding),
            (width + padding, f64::from(depth) + padding),
            (-padding, f64::from(depth) + padding),
        ]
        .into_iter()
        .map(|(u, v)| {
            Ok(Point::new(
                geometry::scaled(scale, cos * u - sin * v + x, true)?,
                geometry::scaled(scale, sin * u + cos * v + y, true)?,
            ))
        })
        .collect::<Result<Vec<_>, SliceError>>()?,
    );
    let Some(zone) = geometry::zone(settings, scale, hull)? else {
        return Ok(());
    };
    let mut offenders = 0usize;
    let mut link = None;
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        // PrintObject::max_z is measured from the bed using the model object's first instance.
        let top = geometry::object_top(source, scale)?;
        for index in object
            .print_objects
            .iter()
            .flat_map(|object| &object.instance_indices)
        {
            let source_instance = &source.instances()[*index];
            let instance = geometry::instance_hull(source, source_instance.transform(), scale)?;
            if instance.points().is_empty() {
                continue;
            }
            let clearance = geometry::clearance(&zone, &instance, top, scale)?;
            if !clearance.near_nozzle && !clearance.near_body {
                continue;
            }
            offenders += 1;
            link = offender_link(offenders, source, source_instance);
        }
    }
    if offenders == 0 {
        return Ok(());
    }
    Err(SliceError::LayeredPrintCollision {
        message: MESSAGE.to_owned(),
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    })
}

fn offender_link(
    offenders: usize,
    source: &crate::ProjectObject,
    instance: &crate::ProjectInstance,
) -> Option<WarningLink> {
    if offenders == 1 {
        Some(WarningLink::object(ObjectRef::from_instance(
            source, instance,
        )))
    } else {
        None
    }
}
