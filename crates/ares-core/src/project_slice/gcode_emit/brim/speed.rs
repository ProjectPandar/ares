//! Model.cpp:2976-3010,3222-3255: global table and object-config speed lookup.

use crate::{
    options::{FloatOrPercent, ObjectOptionOverrides, RegionOptionOverrides},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

pub(super) fn find_max_speed(traversal: &PreparedPostClassicTraversal, object_index: usize) -> f64 {
    let global = &traversal.resolved.views.full.process;
    let (source_index, _) = traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity();
    let source = &traversal.project.objects()[source_index];
    let object = source.object_overrides();
    let region = source.region_overrides();
    let speeds = [
        global.region.inner_wall_speed.get_at(0),
        global.region.outer_wall_speed.get_at(0),
        global.region.sparse_infill_speed.get_at(0),
        global.region.internal_solid_infill_speed.get_at(0),
        global.region.top_surface_speed.get_at(0),
        global.object.support_speed.get_at(0),
    ];
    // Non-speed keys such as extruder also select the object-key branch.
    if object == &ObjectOptionOverrides::default() && region == &RegionOptionOverrides::default() {
        return speeds
            .into_iter()
            .fold(0.0, |max, speed| if speed > max { speed } else { max });
    }
    let inner = region
        .inner_wall_speed
        .as_ref()
        .map_or(speeds[0], |speed| speed.get_at(0));
    let mut outer = if region.inner_wall_speed.is_some() {
        speeds[1] / speeds[0] * inner
    } else {
        speeds[1]
    };
    if let Some(speed) = &region.outer_wall_speed {
        outer = speed.get_at(0);
    }
    let support = object
        .support_speed
        .as_ref()
        .map_or(speeds[5], |speed| speed.get_at(0));
    // Model.cpp:3498-3506: the sorted object keys are read first, then the
    // small speeds resolve against the object's own outer/support speed.
    let small_perimeter = region
        .small_perimeter_speed
        .as_ref()
        .map_or(0.0, |speed| resolve_small_speed(speed.get_at(0), outer));
    let small_support = object
        .small_support_perimeter_speed
        .as_ref()
        .map_or(0.0, |speed| resolve_small_speed(speed.get_at(0), support));
    let speeds = [
        inner,
        outer,
        region
            .sparse_infill_speed
            .as_ref()
            .map_or(speeds[2], |speed| speed.get_at(0)),
        region
            .internal_solid_infill_speed
            .as_ref()
            .map_or(speeds[3], |speed| speed.get_at(0)),
        region
            .top_surface_speed
            .as_ref()
            .map_or(speeds[4], |speed| speed.get_at(0)),
        support,
        small_perimeter,
        small_support,
    ];
    // Retain the operand order of the upstream nested std::max calls.
    let max = speeds
        .into_iter()
        .rev()
        .fold(-1.0, |max, speed| if speed < max { max } else { speed });
    if max <= 0.0 { 250.0 } else { max }
}

fn resolve_small_speed(speed: FloatOrPercent, base: f64) -> f64 {
    match speed {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(percent) => base * percent.0 / 100.0,
    }
}
