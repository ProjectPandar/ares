//! `TimelapsePosPicker` port (`GCode/TimelapsePosPicker.cpp`).
//!
//! Covers current-layer picking for traditional by-layer and by-object
//! prints (raft-adjusted instance boxes, camera limits, by-object rod
//! exclusions and path collisions, liftable-extruder height gaps), smooth
//! all-layer picking, and `get_is_clear_to_x0`.

use crate::geometry::{self, CoordinateScale, JoinType, Point, Polygon};
use crate::options::Nullable;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::wipe_tower;

mod clear;
mod object_exclusions;
mod pick;
mod scene;

use object_exclusions::{ExclusionSpec, ObjectExclusions, RodInput};
use scene::Scene;

const FILTER_THRESHOLD_MM: f64 = 5.0;

/// `Slic3r::scale_`: runtime `SCALING_FACTOR` divisor (`libslic3r.h:106`).
pub(super) fn scale_value(value: f64, scale: CoordinateScale) -> f64 {
    value / scale.factor()
}

/// `coord_t(scale_(...))`: truncation to the runtime lattice.
pub(super) fn scale_trunc(value: f64, scale: CoordinateScale) -> i64 {
    scale_value(value, scale) as i64
}

/// `Point{scale_(x), scale_(y)}` selects `Point(double, double)`, which rounds.
pub(super) fn scale_round(value: f64, scale: CoordinateScale) -> i64 {
    scale_value(value, scale).round() as i64
}

/// `Point{unscale_(x), unscale_(y)}` rounds each coordinate.
fn to_unscaled(point: Point, scale: CoordinateScale) -> (i32, i32) {
    (
        scale.unscale(point.x()).round() as i32,
        scale.unscale(point.y()).round() as i32,
    )
}

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct PickerCache {
    exclusions: Option<ObjectExclusions>,
    all_layer_pos: Option<Point>,
}

pub(super) struct PickerInput<'a> {
    pub(super) xy_offset: (f64, f64),
    pub(super) tower: Option<&'a wipe_tower::Integration>,
    pub(super) picture_extruder: usize,
    pub(super) current_extruder: usize,
    pub(super) layer_z: f64,
    pub(super) current_object: Option<usize>,
    pub(super) printed_objects: &'a [usize],
    pub(super) writer_position: (f64, f64),
    pub(super) target: Option<Point>,
    pub(super) pick: bool,
    pub(super) clear_to_x0: bool,
}

#[derive(Default)]
pub(super) struct PickerOutput {
    pub(super) position: Option<(i32, i32)>,
    pub(super) clear_to_x0: bool,
}

pub(super) fn bounding_box_polygon(
    bounds: (f64, f64, f64, f64),
    scale: CoordinateScale,
) -> Polygon {
    let (min_x, min_y, max_x, max_y) = bounds;
    Polygon::new(vec![
        Point::new(scale_round(min_x, scale), scale_round(min_y, scale)),
        Point::new(scale_round(max_x, scale), scale_round(min_y, scale)),
        Point::new(scale_round(max_x, scale), scale_round(max_y, scale)),
        Point::new(scale_round(min_x, scale), scale_round(max_y, scale)),
    ])
}

/// Camera limit (`TimelapsePosPicker.cpp:353-367`): the first-instance bbox
/// inflated by `sqrt(2) * (int(clearance) / 2)` in the first quadrant.
pub(super) fn camera_limit_polygon(
    bounds: (f64, f64, f64, f64),
    clearance: f64,
    scale: CoordinateScale,
) -> Polygon {
    let radius = (clearance as i32) / 2;
    let inflate = std::f64::consts::SQRT_2 * f64::from(radius);
    let clamp = |value: f64| scale_value(value, scale).max(0.0).round() as i64;
    let (min_x, min_y, max_x, max_y) = (
        clamp(bounds.0 - inflate),
        clamp(bounds.1 - inflate),
        clamp(bounds.2 + inflate),
        clamp(bounds.3 + inflate),
    );
    Polygon::new(vec![
        Point::new(0, 0),
        Point::new(max_x, min_y),
        Point::new(max_x, max_y),
        Point::new(min_x, max_y),
    ])
}

/// `expand_object_projection` (`TimelapsePosPicker.cpp:289-309`): the
/// radius is a float and the first offset ring is retained.
pub(super) fn expand_object_projection(
    poly: &Polygon,
    by_object: bool,
    higher_than_curr: bool,
    clearance: f64,
    scale: CoordinateScale,
) -> Result<Option<Polygon>, geometry::ClipperError> {
    let radius = if by_object {
        if higher_than_curr {
            scale_value(clearance, scale) as f32
        } else {
            scale_value(clearance / 2.0, scale) as f32
        }
    } else {
        scale_value(clearance / 2.0, scale) as f32
    };
    Ok(
        geometry::raw_offset_paths(std::slice::from_ref(poly), radius, JoinType::Miter, 3.0)?
            .into_iter()
            .next(),
    )
}

fn configured_height_gap(traversal: &PreparedPostClassicTraversal) -> Option<(usize, i32)> {
    let full = &traversal.resolved.views.full;
    if full.project.print.nozzle_diameter.0.len() <= 1 {
        return None;
    }
    let values = &full.printer.remaining.extruder_printable_height.0;
    if values.len() <= 1 {
        return None;
    }
    let (Nullable::Value(first), Nullable::Value(second)) = (&values[0], &values[1]) else {
        return None;
    };
    let first = first.0;
    let second = second.0;
    let gap = (first - second).abs() as i32;
    let liftable: usize = if first < second { 0 } else { 1 };
    Some((liftable, gap))
}

pub(super) fn select(
    traversal: &PreparedPostClassicTraversal,
    cache: &mut PickerCache,
    input: &PickerInput<'_>,
) -> PickerOutput {
    let full = &traversal.resolved.views.full;
    let print = &full.process.print;
    let scale = traversal.scale;
    let by_object = print.print_sequence == crate::ProcessPrintSequence::ByObject;
    let gap = configured_height_gap(traversal);
    let applicable_gap = if input.current_extruder != input.picture_extruder
        && gap.is_some_and(|(liftable, _)| input.picture_extruder != liftable)
    {
        gap.map_or(0, |(_, gap)| gap) as f32
    } else {
        0.0f32
    };
    let mut output = PickerOutput {
        position: None,
        clear_to_x0: true,
    };
    if input.clear_to_x0 {
        output.clear_to_x0 = clear::is_clear_to_x0(&clear::ClearSpec {
            traversal,
            xy_offset: input.xy_offset,
            clearance: full.printer.remaining.extruder_clearance_radius.0,
            printed_objects: input.printed_objects,
            layer_z: input.layer_z,
            writer_position: input.writer_position,
            by_object,
        })
        .unwrap_or(true);
    }
    if !input.pick {
        return output;
    }
    if print.timelapse_type == crate::ProcessTimelapseType::Smooth {
        if !by_object && input.layer_z >= f64::from(applicable_gap) {
            let point = *cache.all_layer_pos.get_or_insert_with(|| {
                pick_all_layer(traversal, input).unwrap_or(Point::new(0, 0))
            });
            output.position = Some(to_unscaled(point, traversal.scale));
        }
        return output;
    }
    let height_gap = -applicable_gap;
    let z_low = if height_gap < 0.0 {
        (input.layer_z + f64::from(height_gap)) as f32
    } else {
        input.layer_z as f32
    };
    let z_high = if height_gap < 0.0 {
        input.layer_z as f32
    } else {
        (input.layer_z + f64::from(height_gap)) as f32
    };
    if z_low <= 0.0 {
        return output;
    }
    output.position = pick_current_layer(
        traversal,
        cache,
        input,
        (z_low as i32, z_high as i32),
        by_object,
    )
    .map(|point| to_unscaled(point, scale));
    output
}

fn pick_current_layer(
    traversal: &PreparedPostClassicTraversal,
    cache: &mut PickerCache,
    input: &PickerInput<'_>,
    z_range: (i32, i32),
    by_object: bool,
) -> Option<Point> {
    let full = &traversal.resolved.views.full;
    let clearance = full.printer.remaining.extruder_clearance_radius.0;
    let scale = traversal.scale;
    let scene = Scene::new(traversal, input.tower).ok()?;
    let (center, unplaceable, path_collision) = if by_object {
        let layer_object = input
            .current_object
            .map(|object| object_exclusions::layer_object_index(traversal, object));
        let exclusions = ObjectExclusions::new(ExclusionSpec {
            traversal,
            xy_offset: input.xy_offset,
            clearance,
            object_list: input.printed_objects,
            current_object: layer_object,
            by_object: true,
            z_target: Some(input.layer_z as f32),
        })
        .ok()?;
        let center = input.printed_objects.last().map_or_else(
            || exclusions.center(),
            |&object| object_exclusions::object_center(traversal, input.xy_offset, object),
        );
        let mut unplaceable = exclusions.unplaceable(z_range).ok()?;
        let rod = object_exclusions::rod_limit_areas(&RodInput {
            traversal,
            xy_offset: input.xy_offset,
            clearance,
            object_list: input.printed_objects,
            current_object: input.printed_objects.last().copied(),
            layer_z: input.layer_z,
            writer_position: input.writer_position,
            plate_height: scene.plate_height(),
            plate_width: scene.plate_width(),
            bed: scene.bed(),
        })
        .ok()?;
        if !rod.is_empty() {
            unplaceable = geometry::union_expolygons_at(&unplaceable, &rod, scale).ok()?;
        }
        let subset = input
            .printed_objects
            .split_last()
            .map_or(&[][..], |(_, prefix)| prefix);
        let without = ObjectExclusions::new(ExclusionSpec {
            traversal,
            xy_offset: input.xy_offset,
            clearance,
            object_list: subset,
            current_object: layer_object,
            by_object: true,
            z_target: Some(input.layer_z as f32),
        })
        .ok()?;
        let slices = without.layer_slices(z_range).ok()?;
        let path_collision = if rod.is_empty() {
            slices
        } else {
            geometry::union_expolygons_at(&slices, &rod, scale).ok()?
        };
        (center, unplaceable, path_collision)
    } else {
        if cache.exclusions.is_none() {
            let all_objects: Vec<usize> = (0..traversal.objects.len()).collect();
            let exclusions = ObjectExclusions::new(ExclusionSpec {
                traversal,
                xy_offset: input.xy_offset,
                clearance,
                object_list: &all_objects,
                current_object: None,
                by_object: false,
                z_target: None,
            })
            .ok()?;
            cache.exclusions = Some(exclusions);
        }
        let exclusions = cache.exclusions.as_ref()?;
        (
            exclusions.center(),
            exclusions.unplaceable(z_range).ok()?,
            Vec::new(),
        )
    };
    let printable = scene.printable_for(input.picture_extruder);
    let safe = geometry::difference_ex_at(&printable, &unplaceable, scale).ok()?;
    let threshold = scale_value(FILTER_THRESHOLD_MM, scale) as f32;
    let safe = geometry::opening_ex_at(&safe, threshold, JoinType::Miter, 3.0, scale).ok()?;
    pick::pick_pos_internal(
        pick::Scoring::new(center, input.target),
        &safe,
        &path_collision,
        by_object,
        scale,
    )
    .ok()
}

fn pick_all_layer(
    traversal: &PreparedPostClassicTraversal,
    input: &PickerInput<'_>,
) -> Option<Point> {
    let full = &traversal.resolved.views.full;
    let clearance = full.printer.remaining.extruder_clearance_radius.0;
    let scale = traversal.scale;
    let all_objects: Vec<usize> = (0..traversal.objects.len()).collect();
    let exclusions = ObjectExclusions::new(ExclusionSpec {
        traversal,
        xy_offset: input.xy_offset,
        clearance,
        object_list: &all_objects,
        current_object: None,
        by_object: false,
        z_target: None,
    })
    .ok()?;
    let unplaceable = exclusions.all_unplaceable().ok()?;
    let scene = Scene::new(traversal, input.tower).ok()?;
    let printable = scene.smooth_printable().ok()?;
    let safe = geometry::difference_ex_at(&printable, &unplaceable, scale).ok()?;
    let threshold = scale_value(FILTER_THRESHOLD_MM, scale) as f32;
    let safe = geometry::opening_ex_at(&safe, threshold, JoinType::Miter, 3.0, scale).ok()?;
    pick::pick_pos_internal(
        pick::Scoring::new(exclusions.center(), None),
        &safe,
        &[],
        false,
        scale,
    )
    .ok()
}
