use crate::{
    ProcessInfillPattern, SliceError,
    fill::rectilinear::{MonotonicFillParams, fill_monotonic_surface, fill_rectilinear_surface},
    geometry::{BoundingBox, Point, Polyline},
    project_slice::{
        fill_entities::SurfaceCall, group_fills::SurfaceFill,
        prepare_infill::external_surfaces::LayerBodyBounds,
    },
};

pub(super) fn append(
    (fill, pattern): (SurfaceFill, ProcessInfillPattern),
    call: SurfaceCall,
    (object_bounds, body_bounds): (BoundingBox, LayerBodyBounds<'_>),
    result: &mut Vec<Polyline>,
) -> Result<(), SliceError> {
    // Upstream `generate_sparse_infill_polylines_for_anchoring`
    // (`Fill.cpp:1394`) creates `Fill::new_from_type(pattern)` for
    // every linear pattern — `FillRectilinear`/`FillMonotonic`/
    // `FillLine`/`FillZigZag`/`FillCrossZag`/`FillLockedZag`/
    // `FillMonotonicLines`/`FillAlignedRectilinear` all share the
    // rectilinear/monotonic core (`fill_surface` `monotonic` flag).
    let params = MonotonicFillParams {
        dont_alternate_fill_direction: call.dont_alternate_fill_direction,
        layer_angle_fixed: pattern == ProcessInfillPattern::AlignedRectilinear,
        spacing: fill.params.spacing,
        overlap: 0.0,
        density: (0.01_f64 * f64::from(fill.params.density)) as f32,
        angle: fill.params.angle,
        layer_index: call.layer_id,
        thickness_layers: fill.representative.thickness_layers.max(1),
        fixed_angle: fill.params.fixed_angle,
        bridge_angle: None,
        reference_point: Point::new(0, 0),
        dont_adjust: false,
        // `FillMonotonicLines` forces `anchor_length_max = 0`
        // (`FillRectilinear.cpp:3676-3682`).
        anchor_length_max: if pattern == ProcessInfillPattern::MonotonicLine {
            0.0
        } else {
            fill.params.anchor_length_max
        },
        link_max_length: 0.0,
        consistent_pattern: pattern.has_consistent_pattern(),
        // Fill.cpp:1645–1679 leaves the layer shift at the fresh FillParams default.
        horiz_move: 0.0,
        extended_object_min_x: None,
        extended_object_max_x: None,
        locked_zag: false,
    };
    let generate = if matches!(
        pattern,
        ProcessInfillPattern::Monotonic | ProcessInfillPattern::MonotonicLine
    ) {
        fill_monotonic_surface
    } else {
        fill_rectilinear_surface
    };
    let body_bounds = body_bounds.when_separated(fill.params.separated_infills);
    for expolygon in fill.expolygons {
        let params = params.with_bounding_box(body_bounds.for_surface(&expolygon, object_bounds)?);
        // The anchoring params are fresh (`Fill.cpp:1646-1668`):
        // `params.pattern` is never assigned there, so it keeps
        // the `ipRectilinear` default (`FillBase.hpp:109`) and
        // the `FillRectilinear.cpp:3491-3501` dispatch reduces
        // to full-infill or multiline==1 -> by-lines, otherwise
        // by-multilines, for every pattern routed here. Emit
        // assigns the configured pattern (`Fill.cpp:1449`).
        let by_lines = params.density > 0.9999 || fill.params.multiline == 1;
        let generated = if by_lines {
            generate(&expolygon, params, call.scale)
        } else {
            crate::fill::rectilinear_multiline::fill_surface(
                &expolygon,
                params,
                fill.params.multiline,
                fill.params.anchor_length,
                call.scale,
            )
        };
        result.extend(
            generated
                .map_err(super::super::transaction::geometry_error)?
                .polylines,
        );
    }
    Ok(())
}
