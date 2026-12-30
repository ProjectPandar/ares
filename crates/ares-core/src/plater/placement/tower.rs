//! Prime-tower footprint and reserved-zone/outside checks
//! (`PartPlate.cpp:1170-1264`, `3DScene.cpp:1408-1440`).

use super::text;
use crate::geometry::{Point, Polygon, difference_polygons_paths, union_polygons_paths};
use crate::options::ProcessPrintSequence;
use crate::plater::selection::instance_bounding_box;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::{DynamicPrintConfig, get_at};
use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    estimate_footprint, resolve_wipe_tower_type,
};
use crate::{Project, ProjectSettings, SliceError};

const EPSILON: f64 = 1e-4;

fn scaled(value: f64) -> i64 {
    (value / 1e-6) as i64
}

fn tower_is_printed(
    project: &Project,
    config: &DynamicPrintConfig,
    plate_keys: &[(usize, usize)],
) -> bool {
    if !config.option("enable_prime_tower").bool() {
        return false;
    }
    let used = config.option("filament_colour").strings().len();
    if used == 0 {
        return true;
    }
    let smooth = config.option("timelapse_type").key() == "1";
    if smooth || config.option("enable_wrapping_detection").bool() {
        return true;
    }
    let mixed = config
        .option("filament_is_mixed")
        .bools()
        .iter()
        .any(|&value| value);
    let printable = plate_keys
        .iter()
        .filter(|&&(object, instance)| {
            project.objects()[object]
                .instances()
                .get(instance)
                .is_some_and(|placed| placed.printable())
        })
        .count();
    let by_object =
        project.settings().process.print.print_sequence == ProcessPrintSequence::ByObject;
    !((used == 1 && !mixed) || (by_object && printable > 1))
}

/// `PartPlate::imex_wipe_tower_hull` (`PartPlate.cpp:1170-1246`) / the
/// scene tower footprint: the tower polygon in plate-list/world coordinates.
pub(super) struct TowerContext<'a> {
    pub(super) project: &'a Project,
    pub(super) settings: &'a ProjectSettings,
    pub(super) is_bbl: bool,
    pub(super) used_filaments: &'a [usize],
    pub(super) config: &'a DynamicPrintConfig,
    pub(super) plate_keys: &'a [(usize, usize)],
    pub(super) source: usize,
    pub(super) origin: (f64, f64),
}

pub(super) fn tower_hull(context: &TowerContext<'_>) -> Result<Option<Polygon>, SliceError> {
    let TowerContext {
        project,
        settings,
        is_bbl,
        used_filaments,
        config,
        plate_keys,
        source,
        origin,
        ..
    } = *context;
    if !tower_is_printed(project, config, plate_keys) {
        return Ok(None);
    }
    let mut slots: Vec<u32> = used_filaments.iter().map(|&slot| slot as u32).collect();
    let tower_filament = config.option("wipe_tower_filament").int() as i32;
    if tower_filament > 0 && slots.len() > 1 && !slots.contains(&(tower_filament as u32 - 1)) {
        slots.push(tower_filament as u32 - 1);
    }
    let layer_height = config.option("layer_height").float();
    let (mut min_layer, mut max_height) = (f64::MAX, 0.0_f64);
    for &(object_index, instance) in plate_keys {
        let object = &project.objects()[object_index];
        let Some(placed) = object.instances().get(instance) else {
            continue;
        };
        if !placed.printable() {
            continue;
        }
        let (min, max) = instance_bounding_box(project, (object_index, instance));
        max_height = max_height.max(max[2] - min[2]);
        min_layer = min_layer.min(
            object
                .object_overrides()
                .layer_height
                .map_or(layer_height, |height| height.0),
        );
    }
    if min_layer == f64::MAX {
        min_layer = layer_height;
    }
    let tower_type = resolve_wipe_tower_type(config, is_bbl);
    let footprint = estimate_footprint(config, tower_type, &slots, min_layer, max_height);
    if footprint.width < EPSILON || footprint.depth < EPSILON {
        return Ok(None);
    }
    let x = get_at(&settings.project.print.wipe_tower_x.0, source).0;
    let y = get_at(&settings.project.print.wipe_tower_y.0, source).0;
    let (width, depth, brim) = (footprint.width, footprint.depth, footprint.brim_width);
    let mut hull = Polygon::new(vec![
        Point::new(scaled(x - brim), scaled(y - brim)),
        Point::new(scaled(x + width + brim), scaled(y - brim)),
        Point::new(scaled(x + width + brim), scaled(y + depth + brim)),
        Point::new(scaled(x - brim), scaled(y + depth + brim)),
    ]);
    let rotation = config.option("wipe_tower_rotation_angle").float();
    if rotation != 0.0 {
        let (sin, cos) = rotation.to_radians().sin_cos();
        let anchor = (scaled(x), scaled(y));
        for point in hull.points_mut() {
            let dx = (point.x() - anchor.0) as f64;
            let dy = (point.y() - anchor.1) as f64;
            *point = Point::new(
                anchor.0 + (cos * dx - sin * dy).round() as i64,
                anchor.1 + (sin * dx + cos * dy).round() as i64,
            );
        }
    }
    let shift = Point::new(scaled(origin.0), scaled(origin.1));
    for point in hull.points_mut() {
        *point = Point::new(point.x() + shift.x(), point.y() + shift.y());
    }
    Ok(Some(hull))
}

pub(super) fn tower_imex_or_outside(
    context: &TowerContext<'_>,
    zones: &crate::arrangement::imex_zones::ImexZoneLayout,
) -> Result<(Option<&'static str>, bool), SliceError> {
    let Some(hull) = tower_hull(context)? else {
        return Ok((None, false));
    };
    if crate::arrangement::imex_zones::imex_hull_violates_zones(&zones.secondary_zone_boxes, &hull)
        || crate::arrangement::imex_zones::imex_hull_violates_zones(&zones.collision_zones, &hull)
    {
        return Ok((Some(text::IMEX_TOWER), false));
    }
    let (origin_x, origin_y) = context.origin;
    let translate = |points: &[crate::Point2d]| -> Vec<Point> {
        points
            .iter()
            .map(|point| Point::new(scaled(point.x + origin_x), scaled(point.y + origin_y)))
            .collect()
    };
    let remaining = &context.settings.printer.remaining;
    let extruder_polys: Vec<Polygon> = remaining
        .extruder_printable_area
        .0
        .iter()
        .filter(|area| !area.is_empty())
        .map(|area| Polygon::new(translate(area)))
        .collect();
    let printable = if extruder_polys.is_empty() {
        Polygon::new(translate(&remaining.printable_area.0))
    } else {
        let union = union_polygons_paths(&extruder_polys)
            .map_err(|_| SliceError::InvalidInput("placement polygon clip failed".to_owned()))?;
        let Some(first) = union.into_iter().next() else {
            return Ok((None, false));
        };
        first
    };
    let remaining_parts = difference_polygons_paths(&[hull], &[printable])
        .map_err(|_| SliceError::InvalidInput("placement polygon clip failed".to_owned()))?;
    Ok((None, !remaining_parts.is_empty()))
}
