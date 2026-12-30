//! Model::setPrintSpeedTable bed geometry and Brim.cpp:636-686 subtraction.
use crate::{
    BedExcludeVolumeMode, DynamicPrintConfig, Point2d, ProcessPrintSequence,
    ProjectFilamentMapMode, SliceError,
    bed_exclusion::{
        ExclusionFilamentMap, bed_exclusion_extruder_for_filament, get_bed_excluded_regions,
        get_bed_excluded_regions_by_extruder,
    },
    geometry::{
        CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon, difference_ex,
        difference_polygons_ex, difference_polygons_paths, offset_expolygons, offset_paths,
        union_ex,
    },
    project::raw_settings::RawConfigValue,
    project_slice::{
        extrusion_islands::RegionToolUsage,
        gcode_emit::tool_ordering::LayerTools,
        perimeters::{classic::traversal::PreparedPostClassicTraversal, types::Flow},
    },
};

use super::{brim_geometry_error, scaled_f64};

#[derive(Clone, Copy)]
pub(super) enum CollisionVolumeSource {
    Shared,
    Extruder(usize),
}

pub(super) fn collision_volume_source(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    first_layer: &[RegionToolUsage],
) -> Result<Option<CollisionVolumeSource>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let printer = &settings.printer.remaining;
    let nozzle_count = settings.project.print.nozzle_diameter.0.len();
    if printer.bed_exclude_volume_mode == BedExcludeVolumeMode::Shared {
        return Ok(
            (nozzle_count == 1 && !printer.bed_exclude_volumes.0.trim().is_empty())
                .then_some(CollisionVolumeSource::Shared),
        );
    }
    let mode = settings.project.gcode.filament_map_mode;
    if printer.bed_exclude_volume_mode != BedExcludeVolumeMode::PerExtruder
        || nozzle_count <= 1
        || settings.process.print.print_sequence != ProcessPrintSequence::ByLayer
        || settings.process.print.combine_brims.0
        || mode != ProjectFilamentMapMode::Manual
        || printer
            .extruder_bed_exclude_volumes
            .0
            .iter()
            .all(|volume| volume.trim().is_empty())
    {
        return Ok(None);
    }

    let Some(logical) = first_layer_wall_filament(traversal, object_index, first_layer) else {
        return Ok(None);
    };
    let raw = &traversal.project.documents().project_settings_raw;
    let saved_map = &traversal.project.settings().project.gcode.filament_map.0;
    // Materialization pads the applied map; a padded slot is not an explicit assignment.
    if raw.get("filament_map").is_none()
        || saved_map.get(logical).is_none()
        || raw
            .get("filament_is_mixed")
            .and_then(|flags| flags.element(logical))
            .and_then(RawConfigValue::token)
            .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
        || crate::print::validate::project_is_bbl(settings, raw, None)?
    {
        return Ok(None);
    }

    let physical_count = nozzle_count.max(printer.extruder_printable_area.0.len());
    let applied = &traversal.resolved.applied_filament_map.0;
    if !applied
        .get(logical)
        .is_some_and(|slot| slot.0 > 0 && slot.0 as usize <= physical_count)
    {
        return Ok(None);
    }
    let configured = applied.iter().map(|slot| slot.0).collect::<Vec<_>>();
    let map = ExclusionFilamentMap {
        configured: &configured,
        mode,
        is_bambu: false,
        automatic_map_resolved: true,
    };
    let slot = bed_exclusion_extruder_for_filament(logical, &map, physical_count);
    Ok(usize::try_from(slot)
        .ok()
        .map(CollisionVolumeSource::Extruder))
}

// ToolOrdering.cpp:851–867 / Print.cpp:3241–3263: use the owner's outer wall filament.
fn first_layer_wall_filament(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    first_layer: &[RegionToolUsage],
) -> Option<usize> {
    let input = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let regions = input.as_parts().0.as_parts().0.as_parts().2;
    let mut filaments = first_layer
        .iter()
        .zip(regions)
        .filter(|(usage, _)| usage.perimeters)
        .map(|(_, region)| region.options.outer_wall_filament_id.0);
    let first = filaments.next()?;
    let logical = usize::try_from(first).ok()?.checked_sub(1)?;
    filaments
        .all(|filament| filament == first)
        .then_some(logical)
}

/// `Print.cpp:3242-3263,3822-3842,3860-3862`: 0-based `m_brimFilamentMap` owner.
pub(super) fn owner_filament(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    first_layer: &[RegionToolUsage],
    layer_tools: Option<&LayerTools>,
) -> Option<usize> {
    let (resolved, _) = traversal.print_object_config(object_index);
    let options = &resolved.object;
    let runtime = &traversal.resolved.views.runtime_gcode;
    let soluble = |id: usize| {
        runtime
            .filament_soluble
            .0
            .get(id)
            .is_some_and(|value| value.0)
    };
    let input = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let regions = input.as_parts().0.as_parts().0.as_parts().2;
    let by_object = traversal.resolved.views.full.process.print.print_sequence
        == crate::ProcessPrintSequence::ByObject;
    let selected_slot = |id: i32| match layer_tools {
        Some(tools) => tools.slot_tool(id),
        None => usize::try_from(id.max(1) - 1).unwrap_or(0),
    };
    let wall_min = first_layer
        .iter()
        .zip(regions)
        .filter(|(usage, region)| {
            if !usage.perimeters {
                return false;
            }
            if by_object || !options.flush_into_objects.0 {
                return true;
            }
            let region_options = &region.options;
            (usage.outer_wall_collection
                && soluble(selected_slot(region_options.outer_wall_filament_id.0)))
                || (usage.inner_wall_collection
                    && soluble(selected_slot(region_options.inner_wall_filament_id.0)))
        })
        .map(|(_, region)| region.options.outer_wall_filament_id.0)
        .min();
    let fixed_walls = wall_min.is_some();
    let filament_1based = wall_min.unwrap_or_else(|| {
        let mut fallback = traversal
            .resolved
            .views
            .full
            .filament
            .gcode
            .filament_diameter
            .0
            .len() as i32;
        for (usage, region) in first_layer.iter().zip(regions) {
            if usage.has_extrusions() {
                fallback = fallback.min(region.options.outer_wall_filament_id.0);
            }
        }
        fallback
    });
    let logical = usize::try_from(filament_1based).ok()?.checked_sub(1)?;
    Some(match layer_tools {
        Some(tools) if fixed_walls => tools.extruder(filament_1based),
        Some(tools) => tools.resolve_mixed(logical),
        None => logical,
    })
}

pub(super) fn clip_plate(
    traversal: &PreparedPostClassicTraversal,
    (logical_filament, source): (usize, Option<CollisionVolumeSource>),
    (area, mut forbidden): (Vec<ExPolygon>, Vec<ExPolygon>),
    tower_exclusions: &[ExPolygon],
    (flow, resolution): (Flow, f64),
) -> Result<Vec<ExPolygon>, SliceError> {
    // Brim.cpp:651–659: the tower exclusions are already in the plate frame.
    forbidden.extend_from_slice(tower_exclusions);
    let scale = traversal.scale;
    let printer = &traversal.project.settings().printer.remaining;
    let bed = if printer.extruder_printable_area.0.is_empty() {
        // Brim.cpp:669-675: Model::getBedPolygon() is plate-local.
        let mut bed = polygon(printer.printable_area.0.iter().copied(), scale)?;
        if bed.area() < 0.0 {
            bed.reverse();
        }
        let excluded = printer
            .bed_exclude_area
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .map(|points| polygon(points.iter().copied(), scale))
            .collect::<Result<Vec<_>, _>>()?;
        let bed = if excluded.is_empty() {
            // Model.cpp:3263 skips diff() when there are no exclusion polygons.
            bed
        } else {
            // Model.cpp:3263 selects the first flat difference result.
            difference_polygons_paths(&[bed], &excluded)
                .map_err(brim_geometry_error)?
                .into_iter()
                .next()
                .ok_or_else(|| {
                    SliceError::bed_exclude_covers_bed(
                        &traversal.resolved.views.full,
                        traversal.project.first_plate_id(),
                    )
                })?
        };
        Some(bed)
    } else {
        // Print.cpp:getObjectExtruderMap / Brim.cpp:666,697-699: logical wall → physical slot;
        // a physical slot without a configured area entry adds no bed-exterior border.
        let slot = traversal
            .resolved
            .views
            .full
            .project
            .gcode
            .filament_map
            .0
            .get(logical_filament)
            .and_then(|id| id.0.checked_sub(1))
            .and_then(|slot| usize::try_from(slot).ok());
        printer
            .extruder_printable_area
            .0
            .get(slot.unwrap_or(usize::MAX))
            .or_else(|| printer.extruder_printable_area.0.first())
            .map(|area| polygon(area.iter().copied(), scale))
            .transpose()?
    };
    if let Some(bed) = bed {
        let bed = [bed];
        // Brim.cpp:668: scale_(30.), jtRound, SCALED_RESOLUTION, then nonempty front().
        let expanded = offset_paths(
            &bed,
            scaled_f64(scale, 30.0)? as f32,
            JoinType::Round,
            resolution,
        )
        .map_err(brim_geometry_error)?;
        let border = difference_polygons_ex(&expanded, &bed).map_err(brim_geometry_error)?;
        if let Some(first) = border.into_iter().next() {
            forbidden.push(first);
        }
    }
    let area = difference_ex(&area, &forbidden).map_err(brim_geometry_error)?;
    match source {
        Some(source) if !area.is_empty() => clip_collision_volumes(traversal, source, flow, area),
        _ => Ok(area),
    }
}

/// `Brim.cpp:465–475,687–720`: subtract first-layer collision footprints from the owner's brim.
fn clip_collision_volumes(
    traversal: &PreparedPostClassicTraversal,
    source: CollisionVolumeSource,
    flow: Flow,
    area: Vec<ExPolygon>,
) -> Result<Vec<ExPolygon>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let config = DynamicPrintConfig::new(settings)?;
    let regions = match source {
        CollisionVolumeSource::Shared => get_bed_excluded_regions(&config),
        CollisionVolumeSource::Extruder(slot) => get_bed_excluded_regions_by_extruder(&config)
            .into_iter()
            .nth(slot)
            .unwrap_or_default(),
    };
    let layer_top = settings.process.print.initial_layer_print_height.0.max(0.0);
    let scale = traversal.scale;
    let normal = CoordinateScale::Normal;
    let footprints: Vec<_> = regions
        .into_iter()
        .filter(|region| {
            // ExclusionVolumeGeometry.cpp:49–61: inclusive Z overlap, in mm.
            region.is_collision_volume()
                && layer_top >= region.z_min - 1e-6
                && 0.0 <= region.z_max + 1e-6
        })
        .map(|region| {
            if scale == normal {
                region.polygon
            } else {
                Polygon::new(
                    region
                        .polygon
                        .points()
                        .iter()
                        .map(|point| {
                            let rescale =
                                |coord| scale.scaled_delta(normal.unscale(coord)).round() as i64;
                            Point::new(rescale(point.x()), rescale(point.y()))
                        })
                        .collect(),
                )
            }
        })
        .collect();
    if footprints.is_empty() {
        return Ok(area);
    }

    // Brim.cpp:55–59 and ExclusionVolumeGeometry.cpp:38–45.
    let width_spacing_delta = (flow.scaled_width(scale) - flow.scaled_spacing(scale)).max(0);
    let clearance = (width_spacing_delta + 1) / 2 + scale.scaled_delta(1e-4) as i64;
    let union = union_ex(&footprints, FillRule::NonZero).map_err(brim_geometry_error)?;
    let exclusions = if clearance > 0 {
        offset_expolygons(&union, clearance as f32, JoinType::Miter, 3.0)
            .map_err(brim_geometry_error)?
    } else {
        union
    };
    if exclusions.is_empty() {
        Ok(area)
    } else {
        difference_ex(&area, &exclusions).map_err(brim_geometry_error)
    }
}

fn polygon(
    points: impl Iterator<Item = Point2d>,
    scale: CoordinateScale,
) -> Result<Polygon, SliceError> {
    points
        .map(|point| {
            Ok(Point::new(
                scaled_f64(scale, point.x)? as i64,
                scaled_f64(scale, point.y)? as i64,
            ))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Polygon::new)
}

pub(super) fn translate(area: Vec<ExPolygon>, shift: Point) -> Vec<ExPolygon> {
    area.into_iter()
        .map(|area| {
            let (contour, holes) = area.into_parts();
            let translate_polygon = |polygon: Polygon| {
                let mut points = polygon.into_points();
                for point in &mut points {
                    *point = Point::new(point.x() + shift.x(), point.y() + shift.y());
                }
                Polygon::new(points)
            };
            ExPolygon::new(
                translate_polygon(contour),
                holes.into_iter().map(translate_polygon).collect(),
            )
        })
        .collect()
}
