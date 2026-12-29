//! `Print.cpp:1650-1740,2267-2275` at v2.5.0: the estimated and checked
//! prime tower's clearance checks, warnings and printable-region rejection.

mod geometry;

use crate::{
    DynamicPrintConfig, ProcessPrintSequence, SliceError,
    bed_exclusion::get_bed_excluded_regions,
    geometry::{JoinType, Point, Polygon, difference_polygons_paths, offset_paths},
    project_slice::gcode_emit::wipe_tower_estimate::{
        config::get_at, estimate_footprint, first_layer_outline, resolve_wipe_tower_type,
    },
};
use geometry::{extruders, has_tower, height, printable, rounded_point};

pub(super) fn validate(
    context: &super::layered_clearance::Context<'_>,
    object_hulls: &[Polygon],
    warning: &mut String,
) -> Result<Option<(f32, f32)>, SliceError> {
    let project = context.project;
    let resolved = context.resolved;
    let plate_number = context.plate_number;
    let scale = context.scale;
    let settings = &resolved.views.full;
    let mut config = DynamicPrintConfig::new(settings)?;
    let raw = &project.documents().project_settings_raw;
    for key in ["filament_is_mixed", "filament_mixed_components"] {
        if let Some(value) = raw.get(key)
            && let Some(token) = value.option_token(key).map_err(SliceError::InvalidInput)?
        {
            config.set_deserialize_strict(key, &token)?;
        }
    }
    let slots = extruders(project, resolved, &config, true);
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
            &config,
            resolve_wipe_tower_type(&config, resolved.is_bbl),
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
    let compacted_estimate = if settings.process.print.print_sequence
        == ProcessPrintSequence::ByLayer
        && crate::project_slice::gcode_emit::wipe_tower_sparse_layers_skipped(settings)
        && !extruders(project, resolved, &config, false).is_empty()
        && super::tower::wipe_tower_certain_before_slicing(project, resolved)
    {
        Some((depth, brim))
    } else {
        None
    };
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
    // `Print.cpp:1673-1691`: no tower means empty hulls, so every clearance test below sees
    // empty polygons; a present but degenerate hull offsets to nothing (`:1697-1699`).
    let body = if has_tower(settings) {
        vec![Polygon::new(points.to_vec())]
    } else {
        Vec::new()
    };
    let brim_delta = (f64::from(brim) / scale.factor()) as f32;
    let checked = if config.option("prime_tower_brim_width").float() >= 0.0 {
        offset_paths(&body, brim_delta, JoinType::Miter, 3.0)
            .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?
    } else {
        body.clone()
    };
    let estimated = if body.is_empty() {
        Vec::new()
    } else {
        let mut base = first_layer_outline(
            &config,
            resolve_wipe_tower_type(&config, resolved.is_bbl),
            (f64::from(width), f64::from(depth), max_height),
        );
        base.rotate(cos, sin);
        let shift = rounded_point(f64::from(x), f64::from(y), scale);
        let translated = Polygon::new(
            base.points()
                .iter()
                .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
                .collect(),
        );
        offset_paths(
            std::slice::from_ref(&translated),
            brim_delta,
            JoinType::Miter,
            3.0,
        )
        .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?
    };
    let origin = rounded_point(ox, oy, scale);
    let exclusion: Vec<Polygon> = get_bed_excluded_regions(&config)
        .into_iter()
        .filter(|region| !region.has_z_range)
        .map(|region| translate(&region.polygon, origin))
        .collect();
    let wrapping_enabled = settings.process.gcode.enable_wrapping_detection.0;
    let wrapping = if wrapping_enabled {
        Some(super::layered_wrapping::area(project, settings, scale)?)
    } else {
        None
    };
    use super::layered_wrapping::intersects;
    if intersects(object_hulls, &body)? {
        warning.push_str("Prime tower is too close to others, and collisions may be caused.\n");
    }
    if intersects(&exclusion, &checked)? {
        return Err(super::layered_clearance::collision(
            settings,
            plate_number,
            "Prime tower is too close to an exclusion area, and collisions will be caused.\n",
            None,
        ));
    }
    if let Some(area) = &wrapping
        && intersects(std::slice::from_ref(area), &checked)?
    {
        return Err(super::layered_clearance::collision(
            settings,
            plate_number,
            "Prime tower is too close to the clumping detection area, and collisions will be caused.\n",
            None,
        ));
    }
    if intersects(&exclusion, &estimated)? {
        warning.push_str(
            "Prime tower is too close to an exclusion area. There may be collisions when printing.\n",
        );
    }
    if let Some(area) = &wrapping
        && intersects(std::slice::from_ref(area), &estimated)?
    {
        warning.push_str(
            "Prime tower is too close to the clumping detection area. There may be collisions when printing.\n",
        );
    }
    let mut printable = printable(resolved, scale)?;
    for polygon in &mut printable {
        *polygon = translate(polygon, origin);
    }
    if !difference_polygons_paths(&checked, &printable)
        .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?
        .is_empty()
    {
        let message = if printable.is_empty() {
            "The extruder printable areas share no common area, so the prime tower cannot be printed.\n"
        } else {
            "Prime tower is partially outside the printable area, and it cannot be printed.\n"
        };
        return Err(super::layered_clearance::collision(
            settings,
            plate_number,
            message,
            None,
        ));
    }
    if !difference_polygons_paths(&estimated, &printable)
        .map_err(|error| SliceError::InvalidInput(format!("{error:?}")))?
        .is_empty()
    {
        warning.push_str(
            "Prime tower is partially outside the printable area, and it cannot be printed.\n",
        );
    }
    Ok(compacted_estimate)
}

fn translate(polygon: &Polygon, shift: Point) -> Polygon {
    Polygon::new(
        polygon
            .points()
            .iter()
            .map(|point| Point::new(point.x() + shift.x(), point.y() + shift.y()))
            .collect(),
    )
}
