mod boundary_index;
mod curl;
mod interior;
mod printing_state;
mod sampling;
mod sections;

pub(in crate::project_slice::gcode_emit) use boundary_index::LowerBoundaryIndex;
pub use curl::CurledLine;
pub(in crate::project_slice) use curl::{CurlEstimate, ExternalEntityPoints, estimate_object};
use printing_state::PrintingState;
use sections::{scale_trunc, speed_for_distance, speed_sections};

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

pub(super) struct BoundaryContext<'a> {
    pub(super) tree: &'a LowerBoundaryIndex,
    pub(super) scale: crate::geometry::CoordinateScale,
    pub(super) offset: f32,
    pub(super) minimum_spacing: f64,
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
    };
    let printing = PrintingState {
        sections: &sections,
        original_speed,
        width_inverse: 1.0_f32 / request.properties.width,
        fan_threshold,
    };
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
    context.add_segmentation_points(&scratch.extended_a, &mut scratch.extended_b, &printing);
    process_points(
        &request,
        &context,
        &scratch.extended_b,
        &sections,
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

fn process_points(
    request: &EstimateRequest<'_>,
    context: &BoundaryContext<'_>,
    extended: &[ExtendedPoint],
    sections: &[(f32, f32)],
    processed: &mut Vec<ProcessedPoint>,
) {
    let original_speed = request.original_speed as f32;
    let curled_lines = request
        .options
        .slowdown_for_curled_perimeters
        .then_some(request.geometry.previous_curled)
        .filter(|lines| !lines.is_empty());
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
        if let Some(curled) = curled_lines {
            artificial = curl::artificial_distance(
                curled,
                [(current.x, current.y), (next.x, next.y)],
                request.properties.width,
                request.properties.height,
                request.geometry.scale,
            );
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
