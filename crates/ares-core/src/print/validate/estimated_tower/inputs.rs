use crate::{
    Point2d, Point3d, Project, ProjectObject, ProjectSettings, ProjectVolumeType, SliceError,
    Transform3d,
    bed_exclusion::get_bed_excluded_regions,
    gcode_processor::CustomGCodeType,
    geometry::{CoordinateScale, Point, Polygon, convex_hull},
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
    let (min, max) = object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(|volume| {
            let matrix = transform.then(volume.transform());
            volume.mesh().vertices().iter().map(move |vertex| {
                matrix
                    .transform_point(Point3d::new(
                        f64::from(vertex.x as f32),
                        f64::from(vertex.y as f32),
                        f64::from(vertex.z as f32),
                    ))
                    .z
            })
        })
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), z| {
            (min.min(z), max.max(z))
        });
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
        shared = crate::geometry::intersection_polygons_paths(&shared, &[polygon(area)])
            .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?;
    }
    Ok(shared)
}

/// `Print.cpp:1603-1606`: each model-part volume's own transformed convex hull.
pub(super) fn volume_hulls(
    object: &ProjectObject,
    transform: Transform3d,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, SliceError> {
    let origin = Point3d::new(0.0, 0.0, 0.0);
    let shift = transform.transform_point(origin);
    let sx = scaled(scale, shift.x)?;
    let sy = scaled(scale, shift.y)?;
    let mut hulls = Vec::new();
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let matrix = transform.without_translation().then(volume.transform());
        let volume_shift = matrix.transform_point(origin);
        let vx = scaled(scale, volume_shift.x)? + sx;
        let vy = scaled(scale, volume_shift.y)? + sy;
        let linear = matrix.without_translation();
        let points = volume
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| {
                let point = linear.transform_point(Point3d::new(
                    f64::from(vertex.x as f32),
                    f64::from(vertex.y as f32),
                    f64::from(vertex.z as f32),
                ));
                Ok(Point::new(
                    scaled(scale, point.x)? + vx,
                    scaled(scale, point.y)? + vy,
                ))
            })
            .collect::<Result<Vec<_>, SliceError>>()?;
        if !points.is_empty() {
            hulls.push(Polygon::new(convex_hull(&points)));
        }
    }
    Ok(hulls)
}

/// `Print.cpp:132-141,218-226`: translated full-height exclusion polygons.
pub(super) fn full_height_exclusions(
    config: &DynamicPrintConfig,
    project: &Project,
    scale: CoordinateScale,
) -> Vec<Polygon> {
    let (ox, oy) = project.plate_origin();
    let shift = rounded_point(ox, oy, scale);
    get_bed_excluded_regions(config)
        .into_iter()
        .filter(|region| !region.has_z_range)
        .map(|region| {
            Polygon::new(
                region
                    .polygon
                    .points()
                    .iter()
                    .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
                    .collect(),
            )
        })
        .collect()
}

/// `Print.cpp:1599-1608`: the wrapping exclusion polygon translated by the plate origin.
pub(super) fn wrapping_polygon(
    settings: &ProjectSettings,
    project: &Project,
    scale: CoordinateScale,
) -> Polygon {
    let (ox, oy) = project.plate_origin();
    Polygon::new(
        settings
            .printer
            .gcode
            .wrapping_exclude_area
            .0
            .iter()
            .map(|point| rounded_point(point.x + ox, point.y + oy, scale))
            .collect(),
    )
}

fn scaled(scale: CoordinateScale, value: f64) -> Result<i64, SliceError> {
    scale
        .checked_scale(value)
        .ok_or_else(|| SliceError::InvalidInput("tower clearance coordinate out of range".into()))
}
