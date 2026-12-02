//! Model::setPrintSpeedTable bed geometry and Brim.cpp:636-686 subtraction.
use crate::{
    BedExcludeVolumeMode, DynamicPrintConfig, Point2d, ProcessBrimType, SliceError,
    bed_exclusion::get_bed_excluded_regions,
    geometry::{
        CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon, difference_ex,
        difference_polygons_ex, difference_polygons_paths, offset_expolygons, offset_paths,
        union_ex,
    },
    project_slice::{
        perimeters::{classic::traversal::PreparedPostClassicTraversal, types::Flow},
        state::global_bed_points,
    },
};

use super::{brim_geometry_error, scaled_f64};

pub(super) fn clip_plate(
    traversal: &PreparedPostClassicTraversal,
    logical_filament: usize,
    (area, mut forbidden): (Vec<ExPolygon>, Vec<ExPolygon>),
    tower_exclusions: &[ExPolygon],
    resolution: f64,
    flow: Flow,
) -> Result<Vec<ExPolygon>, SliceError> {
    // Brim.cpp:651–659: the tower exclusions are already in the plate frame.
    forbidden.extend_from_slice(tower_exclusions);
    let scale = traversal.scale;
    let printer = &traversal.project.settings().printer.remaining;
    let bed = if printer.extruder_printable_area.0.is_empty() {
        // Same printable-area coordinates as PrintVolume::new; O6 owns their frame.
        let mut bed = polygon(
            global_bed_points(&traversal.project, &printer.printable_area.0),
            scale,
        )?;
        if bed.area() < 0.0 {
            bed.reverse();
        }
        let excluded = printer
            .bed_exclude_area
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .map(|points| polygon(global_bed_points(&traversal.project, points), scale))
            .collect::<Result<Vec<_>, _>>()?;
        // Model.cpp:3026 selects the first flat difference result.
        difference_polygons_paths(&[bed], &excluded)
            .map_err(brim_geometry_error)?
            .swap_remove(0)
    } else {
        // Print.cpp:getObjectExtruderMap / Brim.cpp:666: logical wall → physical slot.
        let slot = traversal.resolved.views.full.project.gcode.filament_map.0[logical_filament].0
            as usize
            - 1;
        polygon(
            global_bed_points(&traversal.project, &printer.extruder_printable_area.0[slot]),
            scale,
        )?
    };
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
    let area = difference_ex(&area, &forbidden).map_err(brim_geometry_error)?;
    clip_collision_volumes(traversal, flow, area)
}

/// `Brim.cpp:465–475,712–719`: use the physical nozzle's first-layer collision footprints.
fn clip_collision_volumes(
    traversal: &PreparedPostClassicTraversal,
    flow: Flow,
    area: Vec<ExPolygon>,
) -> Result<Vec<ExPolygon>, SliceError> {
    let settings = &traversal.resolved.views.full;
    let printer = &settings.printer.remaining;
    if area.is_empty()
        || printer.bed_exclude_volumes.as_str().trim().is_empty()
        || printer.bed_exclude_volume_mode != BedExcludeVolumeMode::Shared
        || settings.project.print.nozzle_diameter.0.len() != 1
        || traversal.objects.len() != 1
        || traversal.print_object_config(0).0.object.brim_type != ProcessBrimType::OuterOnly
    {
        return Ok(area);
    }

    let config = DynamicPrintConfig::new(settings)?;
    let layer_top = settings.process.print.initial_layer_print_height.0.max(0.0);
    let scale = traversal.scale;
    let normal = CoordinateScale::Normal;
    let footprints: Vec<_> = get_bed_excluded_regions(&config)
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
