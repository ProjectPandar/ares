//! `Print.cpp:1587-1737::layered_print_cleareance_valid` tower checks,
//! `Print.cpp:1650-1695,1728-1733`, and the compacted estimate.

mod inputs;

use crate::{
    ProcessPrintSequence, Project, ProjectSettings, SliceError,
    geometry::{
        CoordinateScale, JoinType, Point, Polygon, difference_polygons_paths,
        intersection_polygons_paths, offset_paths,
    },
    project::effective_config::types::BoundedResolvedProjectConfig,
    project_slice::gcode_emit::wipe_tower_estimate::{
        config::{DynamicPrintConfig, get_at},
        estimate_footprint, first_layer_outline, resolve_wipe_tower_type,
    },
};
use inputs::{
    extruders, full_height_exclusions, has_tower, height, printable, rounded_point, volume_hulls,
    wrapping_polygon,
};

const OBJECT_WARNING: &str = "Prime tower is too close to others, and collisions may be caused.\n";
const EXCLUSION_HARD: &str =
    "Prime tower is too close to an exclusion area, and collisions will be caused.\n";
const WRAPPING_HARD: &str =
    "Prime tower is too close to the clumping detection area, and collisions will be caused.\n";
const EXCLUSION_WARNING: &str =
    "Prime tower is too close to an exclusion area. There may be collisions when printing.\n";
const WRAPPING_WARNING: &str = "Prime tower is too close to the clumping detection area. There may be collisions when printing.\n";
const PRINTABLE_ERROR: &str =
    "Prime tower is partially outside the printable area, and it cannot be printed.\n";

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_number: u32,
) -> Result<Vec<&'static str>, SliceError> {
    let settings = &resolved.views.full;
    let print_objects = resolved
        .objects
        .iter()
        .flat_map(|object| &object.print_objects);
    let mut print_objects = print_objects.peekable();
    if settings.process.print.print_sequence == ProcessPrintSequence::ByObject
        && (resolved.print_object_count > 1
            || print_objects
                .peek()
                .is_some_and(|object| object.instance_indices.len() > 1))
    {
        return Ok(Vec::new());
    }
    let has_tower = has_tower(settings);
    let scale = CoordinateScale::from_printable_area(&settings.printer.remaining.printable_area);
    let config = if has_tower {
        Some(DynamicPrintConfig::new(settings)?)
    } else {
        None
    };
    let mut body = Vec::new();
    let mut checked = Vec::new();
    let mut estimated = Vec::new();
    let mut others = Vec::new();
    let mut compacted_estimate = None;
    if let Some(config) = &config {
        let slots = extruders(project, resolved, config, true);
        let (mut max_height, mut layer_height) = (0.0_f64, f64::MAX);
        for object in &resolved.objects {
            let source = &project.objects()[object.source_object_index];
            max_height = max_height.max(height(source, source.instances()[0].transform(), scale));
            layer_height = layer_height.min(object.object.layer_height.0);
        }
        // `wipe_tower_data`: cache stays zero with no filaments or no object height.
        let (width, depth, brim) = if slots.is_empty() || max_height < 1e-4 {
            (0.0, 0.0, 0.0)
        } else {
            let footprint = estimate_footprint(
                config,
                resolve_wipe_tower_type(config),
                &slots,
                layer_height,
                max_height,
            );
            (
                footprint.width as f32,
                footprint.depth as f32,
                footprint.brim_width as f32,
            )
        };
        if settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
            && crate::project_slice::gcode_emit::wipe_tower_sparse_layers_skipped(settings)
            && !extruders(project, resolved, config, false).is_empty()
        {
            compacted_estimate = Some((depth, brim));
        }
        let index = (plate_number - 1) as usize;
        let (ox, oy) = project.plate_origin();
        let x = (get_at(config.option("wipe_tower_x").floats(), index) + ox) as f32;
        let y = (get_at(config.option("wipe_tower_y").floats(), index) + oy) as f32;
        let anchor = rounded_point(f64::from(x), f64::from(y), scale);
        let angle = config.option("wipe_tower_rotation_angle").float() as f32;
        let angle = f64::from(std::f32::consts::PI * angle / 180.0_f32);
        let (sin, cos) = angle.sin_cos();
        let points = [
            (x, y),
            (x + width, y),
            (x + width, y + depth),
            (x, y + depth),
        ]
        .map(|(x, y)| {
            let point = rounded_point(f64::from(x), f64::from(y), scale);
            let dx = (point.x() - anchor.x()) as f64;
            let dy = (point.y() - anchor.y()) as f64;
            Point::new(
                (anchor.x() as f64 + cos * dx - sin * dy).round() as i64,
                (anchor.y() as f64 + cos * dy + sin * dx).round() as i64,
            )
        });
        body.push(Polygon::new(points.to_vec()));
        if config.option("prime_tower_brim_width").float() >= 0.0 {
            checked = offset_paths(
                &body,
                (f64::from(brim) / scale.factor()) as f32,
                JoinType::Miter,
                3.0,
            )
            .map_err(clip_error)?;
        } else {
            checked = body.clone();
        }
        let mut base = first_layer_outline(
            config,
            resolve_wipe_tower_type(config),
            (f64::from(width), f64::from(depth), max_height),
        );
        base.rotate(cos, sin);
        let base = Polygon::new(
            base.points()
                .iter()
                .map(|point| Point::new(point.x() + anchor.x(), point.y() + anchor.y()))
                .collect(),
        );
        estimated = offset_paths(
            std::slice::from_ref(&base),
            (f64::from(brim) / scale.factor()) as f32,
            JoinType::Miter,
            3.0,
        )
        .map_err(clip_error)?;
        for object in &resolved.objects {
            let source = &project.objects()[object.source_object_index];
            for index in object
                .print_objects
                .iter()
                .flat_map(|object| &object.instance_indices)
            {
                others.extend(volume_hulls(
                    source,
                    source.instances()[*index].transform(),
                    scale,
                )?);
            }
        }
    }
    let mut printable = printable(resolved, scale)?;
    let (ox, oy) = project.plate_origin();
    let shift = rounded_point(ox, oy, scale);
    for polygon in &mut printable {
        *polygon = Polygon::new(
            polygon
                .points()
                .iter()
                .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
                .collect(),
        );
    }
    let mut warnings = Vec::new();
    if let Some(config) = &config {
        let exclusions = full_height_exclusions(config, project, scale);
        let wrapping = wrapping_polygon(settings, project, scale);
        let wrapping_enabled = settings.process.gcode.enable_wrapping_detection.0;
        if intersects(&others, &body)? {
            warnings.push(OBJECT_WARNING);
        }
        if intersects(&exclusions, &checked)? {
            return Err(layered_collision(settings, plate_number, EXCLUSION_HARD));
        }
        if wrapping_enabled && intersects(std::slice::from_ref(&wrapping), &checked)? {
            return Err(layered_collision(settings, plate_number, WRAPPING_HARD));
        }
        if intersects(&exclusions, &estimated)? {
            warnings.push(EXCLUSION_WARNING);
        }
        if wrapping_enabled && intersects(std::slice::from_ref(&wrapping), &estimated)? {
            warnings.push(WRAPPING_WARNING);
        }
    }
    if !difference_polygons_paths(&checked, &printable)
        .map_err(clip_error)?
        .is_empty()
    {
        return Err(layered_collision(settings, plate_number, PRINTABLE_ERROR));
    }
    if config.is_some()
        && !difference_polygons_paths(&estimated, &printable)
            .map_err(clip_error)?
            .is_empty()
    {
        warnings.push(PRINTABLE_ERROR);
    }
    if let Some(estimate) = compacted_estimate {
        super::compacted_tower::validate(project, resolved, plate_number, scale, estimate)?;
    }
    Ok(warnings)
}

fn intersects(left: &[Polygon], right: &[Polygon]) -> Result<bool, SliceError> {
    Ok(!intersection_polygons_paths(left, right)
        .map_err(clip_error)?
        .is_empty())
}

fn clip_error(error: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("{error:?}"))
}

fn layered_collision(settings: &ProjectSettings, plate_number: u32, message: &str) -> SliceError {
    SliceError::LayeredPrintCollision {
        message: message.to_owned(),
        plate_index: plate_number,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}
