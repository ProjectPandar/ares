mod boundary_index;
mod curl;
mod interior;
mod malformation_filter;
mod printing_state;
mod sampling;
mod sections;

pub(in crate::project_slice::gcode_emit) use boundary_index::LowerBoundaryIndex;
pub use curl::CurledLine;
pub(in crate::project_slice) use curl::{CurlEstimate, ExternalEntityPoints, estimate_object};
use malformation_filter::CurledFilter;
use printing_state::PrintingState;
use sections::{scale_trunc, speed_for_distance, speed_sections};

use std::cell::Cell;

use super::{
    LayerGeometry, MotionOptions, fan,
    features::{PathProperties, is_external_perimeter},
};
use crate::FloatOrPercent;

pub(super) const OVERLAPS: [f64; 6] = [90.0, 75.0, 50.0, 25.0, 13.0, 0.0];
pub(super) const INTERSECTION_EPSILON_MM: f64 = 1e-4;

pub(super) struct EstimateRequest<'a> {
    pub(super) points: &'a [(f64, f64)],
    pub(super) properties: PathProperties<'a>,
    pub(super) geometry: LayerGeometry<'a>,
    pub(super) options: &'a MotionOptions,
    pub(super) on_first_layer: bool,
    pub(super) object_layer_over_raft: bool,
    pub(super) original_speed: f64,
    pub(super) volumetric_speed_limit: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Estimate {
    pub(super) segmented: bool,
    pub(super) fan_active: bool,
}

#[derive(Default)]
pub(super) struct OverhangScratch {
    extended_a: Vec<ExtendedPoint>,
    extended_b: Vec<ExtendedPoint>,
    hits: Vec<(f64, [f64; 2], u32)>,
    interior: Vec<(f64, f32)>,
    pending: Vec<interior::Subspan>,
    pub(super) processed: Vec<ProcessedPoint>,
}

#[derive(Clone, Copy)]
pub(super) struct ProcessedPoint {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) z: f64,
    pub(super) speed: f64,
    pub(super) overlap: f64,
}

#[derive(Clone, Copy)]
pub(super) struct ExtendedPoint {
    x: f64,
    y: f64,
    z: f64,
    distance: f32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct BoundaryQueryCache {
    pub(super) hint_seg: u32,
    pub(super) last_pt: [f64; 2],
    pub(super) last_sq: f64,
    pub(super) last_sign: i32,
    pub(super) has_exact: bool,
    pub(super) exact_signed: f64,
}

pub(super) struct BoundaryContext<'a> {
    pub(super) tree: &'a LowerBoundaryIndex,
    pub(super) scale: crate::geometry::CoordinateScale,
    pub(super) offset: f32,
    pub(super) minimum_spacing: f64,
    pub(super) query_cache: Cell<BoundaryQueryCache>,
}

pub(super) fn estimate(
    request: EstimateRequest<'_>,
    scratch: &mut OverhangScratch,
) -> Option<Estimate> {
    let boundary = request.geometry.previous_layer_boundary?;
    if !request.original_speed.is_finite()
        || !(request.options.enable_overhang_speed || request.options.enable_overhang_bridge_fan)
        || request.on_first_layer
        || request.object_layer_over_raft
        || !matches!(
            request.properties.feature,
            "Inner wall" | "Outer wall" | "Overhang wall" | "Bridge" | "Internal Bridge"
        )
        || request.points.len() < 2
    {
        return None;
    }
    let sections = speed_sections(
        request.properties.width,
        reference_speed(&request),
        request.options,
        request.properties.feature == "Bridge",
    );
    let original_speed = request.original_speed as f32;
    let minimum_slowdown_distance = sections
        .iter()
        .filter(|section| section.1 <= original_speed)
        .map(|section| section.0)
        .reduce(f32::min)
        .unwrap_or(-1.0);
    let fan_threshold = if request.options.enable_overhang_bridge_fan
        && !matches!(request.properties.feature, "Bridge" | "Overhang wall")
    {
        fan::overlap_threshold(request.options.overhang_fan_threshold)
    } else {
        -1.0
    };
    let context = BoundaryContext {
        tree: boundary,
        scale: request.geometry.scale,
        offset: 0.5_f32 * request.properties.width,
        minimum_spacing: f64::from(request.properties.width) * 0.25,
        query_cache: Cell::new(BoundaryQueryCache::default()),
    };
    let printing = PrintingState {
        sections: &sections,
        original_speed,
        width_inverse: 1.0_f32 / request.properties.width,
        fan_threshold,
    };
    let base_speed_unchanged = !request.options.enable_overhang_speed
        || (f64::from(original_speed.round().min(original_speed)) - request.original_speed).abs()
            <= 1.0;
    let safe_target_d = printing.base_distance_limit() - 1e-3_f32;
    let curled_filter = CurledFilter::new(&request);
    if base_speed_unchanged
        && request.properties.explicit_z.is_none()
        && !boundary.is_empty()
        && curled_filter.is_none_or(|f| f.points_free(request.points, request.geometry.scale))
        && path_deeply_supported(&context, request.points, f64::from(safe_target_d))
    {
        return Some(Estimate {
            segmented: false,
            fan_active: false,
        });
    }
    context.add_boundary_intersections(
        request.points,
        request.properties.explicit_z.map(|profile| profile.points),
        &mut scratch.extended_a,
        &mut scratch.hits,
    );
    context.add_interior_points(
        (&mut scratch.extended_a, &mut scratch.extended_b),
        (&mut scratch.interior, &mut scratch.pending),
        minimum_slowdown_distance,
        &printing,
    );
    if base_speed_unchanged
        && scratch
            .extended_a
            .iter()
            .all(|pt| pt.distance <= safe_target_d)
        && curled_filter
            .is_none_or(|f| f.extended_free(&scratch.extended_a, request.geometry.scale))
    {
        return Some(Estimate {
            segmented: false,
            fan_active: false,
        });
    }
    context.add_segmentation_points(&scratch.extended_a, &mut scratch.extended_b, &printing);
    process_points(
        &request,
        &context,
        &scratch.extended_b,
        (&sections, curled_filter),
        &mut scratch.processed,
    );
    let points = &scratch.processed;
    let speed_changes = points
        .iter()
        .any(|point| (point.speed - request.original_speed).abs() > 1.0);
    let threshold = f64::from(fan_threshold);
    let fan_active = fan_threshold >= 0.0 && points[0].overlap <= threshold;
    let fan_changes = fan_threshold >= 0.0
        && points
            .windows(2)
            .any(|pair| (pair[0].overlap <= threshold) != (pair[1].overlap <= threshold));
    Some(Estimate {
        segmented: speed_changes || fan_changes,
        fan_active,
    })
}

fn reference_speed(request: &EstimateRequest<'_>) -> f64 {
    // GCode.cpp:9696–9708: resolve the scarf cap against the flow-capped reference.
    let role_speed = if is_external_perimeter(request.properties.feature) {
        request.options.outer_wall_speed
    } else {
        request.options.inner_wall_speed
    };
    let reference_speed = if role_speed == 0.0 {
        request.volumetric_speed_limit
    } else {
        role_speed
    };
    let reference_speed = if request.options.max_volumetric_speed > 0.0 {
        reference_speed.min(request.volumetric_speed_limit)
    } else {
        reference_speed
    };
    if let (Some(_), Some(speed)) = (request.properties.slope, request.options.scarf.speed) {
        let scarf_cap = match speed {
            FloatOrPercent::Float(value) => value,
            FloatOrPercent::Percent(value) => reference_speed * value.0 / 100.0,
        };
        return reference_speed.min(scarf_cap);
    }
    reference_speed
}

fn path_deeply_supported(
    context: &BoundaryContext<'_>,
    points: &[(f64, f64)],
    safe_target_d: f64,
) -> bool {
    let required_clearance = f64::from(context.offset) - safe_target_d + 1e-3;
    if required_clearance <= 0.0 {
        return false;
    }
    let first = points[0];
    let first_signed = context.signed_distance(first, 0.0);
    if first_signed >= -required_clearance {
        return false;
    }
    let (mut min_x, mut max_x) = (first.0, first.0);
    let (mut min_y, mut max_y) = (first.1, first.1);
    for &(x, y) in &points[1..] {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let max_span_sq = (max_x - first.0).abs().max((min_x - first.0).abs()).powi(2)
        + (max_y - first.1).abs().max((min_y - first.1).abs()).powi(2);
    let first_safe_r = -first_signed - required_clearance;
    if max_span_sq <= first_safe_r * first_safe_r {
        return true;
    }
    let req_sq = required_clearance * required_clearance;
    !points.windows(2).any(|pair| {
        context
            .tree
            .any_segment_within_sq([pair[0].0, pair[0].1], [pair[1].0, pair[1].1], req_sq)
    })
}

fn process_points(
    request: &EstimateRequest<'_>,
    context: &BoundaryContext<'_>,
    extended: &[ExtendedPoint],
    (sections, curled_filter): (&[(f32, f32)], Option<CurledFilter<'_>>),
    processed: &mut Vec<ProcessedPoint>,
) {
    let original_speed = request.original_speed as f32;
    processed.clear();
    processed.reserve(extended.len());
    for index in 0..extended.len() {
        let current = extended[index];
        let next = extended.get(index + 1).copied().unwrap_or(current);
        let mut speed = speed_for_distance(current.distance, sections, original_speed)
            .min(speed_for_distance(next.distance, sections, original_speed))
            .min(original_speed);
        // Existing source curl distance contributes to speed AND overlap.
        let mut artificial = 0.0_f32;
        if let Some(filter) = curled_filter
            && filter.midpoint_near_any(
                (current.x, current.y),
                (next.x, next.y),
                request.geometry.scale,
            )
        {
            artificial = curl::artificial_distance(
                filter.lines,
                [(current.x, current.y), (next.x, next.y)],
                request.properties.width,
                request.properties.height,
                request.geometry.scale,
            );
        }
        // ExtrusionProcessor.hpp:703-706 clamps against calculate_speed(artificial)
        // whenever slowdown_for_curled_edges is enabled, even with empty prev_curled.
        if request.options.slowdown_for_curled_perimeters {
            speed = speed.min(speed_for_distance(artificial, sections, original_speed));
        }
        if !request.options.enable_overhang_speed {
            speed = original_speed;
        }
        let width_inverse = 1.0_f32 / request.properties.width;
        processed.push(ProcessedPoint {
            x: context.scale.unscale(scale_trunc(current.x, context.scale)),
            y: context.scale.unscale(scale_trunc(current.y, context.scale)),
            z: context.scale.unscale(scale_trunc(current.z, context.scale)),
            speed: f64::from(speed),
            overlap: f64::from(
                (1.0_f32 - (current.distance + artificial) * width_inverse)
                    .min(1.0_f32 - (next.distance + artificial) * width_inverse),
            ),
        });
    }
}
