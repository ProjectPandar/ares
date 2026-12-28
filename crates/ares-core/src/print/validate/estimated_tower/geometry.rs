//! Estimator-bound helpers shared with `estimated_tower::validate`.

use crate::{
    Point2d, Point3d, Project, ProjectObject, ProjectVolumeType, SliceError, Transform3d,
    gcode_processor::CustomGCodeType,
    geometry::{CoordinateScale, Point, Polygon, intersection_polygons_paths},
    project::effective_config::types::BoundedResolvedProjectConfig,
    project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig,
};

pub(super) fn has_tower(settings: &crate::ProjectSettings) -> bool {
    !settings.printer.remaining.belt_printer.0
        && settings.process.print.enable_prime_tower.0
        && ((settings.process.gcode.enable_wrapping_detection.0
            && settings.printer.gcode.wrapping_exclude_area.0.len() > 2)
            || settings.process.print.timelapse_type == crate::ProcessTimelapseType::Smooth
            || (!settings.process.print.spiral_mode.0
                && settings.filament.gcode.filament_diameter.0.len() > 1))
}

/// `Print.cpp:686-803`, `PrintRegion.cpp:79-101`: ordered aggregation before final deduplication.
pub(super) fn extruders(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    config: &DynamicPrintConfig,
    include_custom_gcode: bool,
) -> Vec<u32> {
    let count = config.option("filament_diameter").floats().len() as u32;
    let bounded = |index| if index >= count { 0 } else { index };
    let has_brim = resolved.objects.iter().any(|object| {
        let object = &object.object;
        object.raft_layers.0 <= 0
            && (object.brim_type == crate::ProcessBrimType::AutoBrim
                || (object.brim_type != crate::ProcessBrimType::NoBrim
                    && object.brim_width.0 > 0.0))
    });
    let mut slots = Vec::new();
    for region in resolved
        .objects
        .iter()
        .flat_map(|object| &object.all_regions)
    {
        for (included, selector) in [
            (
                region.wall_loops.0 > 0 || has_brim,
                region.outer_wall_filament_id.0,
            ),
            (region.wall_loops.0 > 1, region.inner_wall_filament_id.0),
            (
                region.sparse_infill_density.0 > 0.0,
                region.sparse_infill_filament_id.0,
            ),
            (
                region.sparse_infill_density.0 > 0.0
                    || region.top_shell_layers.0 > 0
                    || region.bottom_shell_layers.0 > 0,
                region.internal_solid_filament_id.0,
            ),
            (
                region.top_shell_layers.0 > 0,
                region.top_surface_filament_id.0,
            ),
            (
                region.bottom_shell_layers.0 > 0,
                region.bottom_surface_filament_id.0,
            ),
        ] {
            if included {
                let index = (selector - 1).max(0) as u32;
                slots.push(bounded(index));
            }
        }
    }
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        for volume in source.volumes().iter().filter(|volume| {
            matches!(
                volume.volume_type(),
                ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
            )
        }) {
            let selector = volume
                .region_overrides()
                .extruder
                .filter(|value| value.0 != 0)
                .or(source.region_overrides().extruder)
                .map_or(1, |value| value.0);
            if selector > 0 {
                slots.push((selector - 1) as u32);
            }
        }
        for range in source.layer_config_ranges() {
            if let Some(selector) = range
                .region_overrides()
                .extruder
                .filter(|value| value.0 > 0)
            {
                slots.push((selector.0 - 1) as u32);
            }
        }
    }
    slots.sort_unstable();
    slots.dedup();
    let mut support = Vec::new();
    let mut uses_current = false;
    for object in resolved
        .objects
        .iter()
        .map(|object| &object.object)
        .filter(|object| {
            object.enable_support.0
                || object.enforce_support_layers.0 > 0
                || object.raft_layers.0 > 0
        })
    {
        for selector in [
            object.support_filament.0,
            object.support_interface_filament.0,
        ] {
            if selector == 0 {
                uses_current = true;
            } else {
                let index = (selector - 1) as u32;
                support.push(bounded(index));
            }
        }
    }
    if uses_current {
        support.extend_from_slice(&slots);
    }
    support.sort_unstable();
    support.dedup();
    slots.extend(support);
    if include_custom_gcode {
        let colour_count = config.option("filament_colour").strings().len();
        for item in project.curr_plate_custom_gcodes().gcodes {
            if item.kind == CustomGCodeType::ToolChange && item.extruder as usize <= colour_count {
                slots.push(item.extruder.wrapping_sub(1) as u32);
            }
        }
    }
    let selected = config.option("wipe_tower_filament").int();
    if selected != 0 && slots.len() > 1 {
        slots.push((selected - 1) as u32);
    }
    slots.sort_unstable();
    slots.dedup();
    slots
}

/// `PrintObject.cpp:161`: the snug transformed model-part extent, scaled by
/// multiplication and truncated into `m_size`, then unscaled by the estimate producer.
pub(super) fn height(
    object: &ProjectObject,
    transform: Transform3d,
    scale: CoordinateScale,
) -> f64 {
    let transform = transform.without_translation();
    let mut bounds = (f64::INFINITY, f64::NEG_INFINITY);
    let mut include = |z: f64| {
        bounds.0 = bounds.0.min(z);
        bounds.1 = bounds.1.max(z);
    };
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let matrix = transform.then(volume.transform());
        if let Some(hull) = volume.mesh().convex_hull_3d() {
            // `ModelVolume::get_convex_hull` is the cached hull transformed by the instance
            // and volume matrices; transform only its vertices instead of the full mesh.
            for &[x, y, z] in &hull.vertices {
                include(
                    matrix
                        .transform_point(Point3d::new(f64::from(x), f64::from(y), f64::from(z)))
                        .z,
                );
            }
        } else {
            for vertex in volume.mesh().vertices() {
                include(
                    matrix
                        .transform_point(Point3d::new(
                            f64::from(vertex.x as f32),
                            f64::from(vertex.y as f32),
                            f64::from(vertex.z as f32),
                        ))
                        .z,
                );
            }
        }
    }
    let (min, max) = bounds;
    let size = ((max - min) * (1.0 / scale.factor())) as i64;
    size as f64 * scale.factor()
}

pub(super) fn rounded_point(x: f64, y: f64, scale: CoordinateScale) -> Point {
    Point::new(
        (x / scale.factor()).round() as i64,
        (y / scale.factor()).round() as i64,
    )
}

pub(super) fn printable(
    resolved: &BoundedResolvedProjectConfig,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, SliceError> {
    let settings = &resolved.views.full;
    let areas = &settings.printer.remaining.extruder_printable_area.0;
    // `Polygon::new_scale` truncates, unlike `Point(double, double)` above.
    let polygon = |area: &[Point2d]| {
        Polygon::new(
            area.iter()
                .map(|point| {
                    Point::new(
                        (point.x / scale.factor()) as i64,
                        (point.y / scale.factor()) as i64,
                    )
                })
                .collect(),
        )
    };
    if settings.project.print.nozzle_diameter.0.len() < 2
        || areas.is_empty()
        || areas.iter().any(|area| area.len() < 3)
    {
        return Ok(vec![polygon(&settings.printer.remaining.printable_area.0)]);
    }
    let mut shared = vec![polygon(&areas[0])];
    for area in &areas[1..] {
        shared = intersection_polygons_paths(&shared, &[polygon(area)])
            .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?;
    }
    Ok(shared)
}
