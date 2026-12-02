//! `sparse_anchoring` per-pattern `match` dispatch, split from `mod.rs` for
//! the <400 LOC rule. Upstream `generate_sparse_infill_polylines_for_anchoring`
//! (`Fill.cpp:1394`) dispatches one generator per sparse infill pattern.

use crate::{
    ProcessInfillPattern, SliceError,
    fill::multiline::{MultilineFillParams, fill_surface as fill_multiline_surface},
    geometry::{BoundingBox, JoinType, Polyline, offset_expolygon},
    project_slice::{
        group_fills::SurfaceFillPattern, prepare_infill::external_surfaces::LayerBodyBounds,
    },
};

mod lightning;

/// `match fill.params.pattern` dispatch for the remaining patterns.
/// Extracted verbatim from `generate_sparse_infill_polylines_for_anchoring`.
pub(super) fn dispatch_tail(
    (pattern, fill): (
        SurfaceFillPattern,
        crate::project_slice::group_fills::SurfaceFill,
    ),
    traversal: &crate::project_slice::perimeters::classic::traversal::types::PreparedPostClassicTraversal,
    (object_index, layer_index, z, object_bounds, body_bounds): (
        usize,
        usize,
        f64,
        BoundingBox,
        LayerBodyBounds<'_>,
    ),
    context: super::AnchoringContext<'_>,
    result: &mut Vec<Polyline>,
) -> Result<(), SliceError> {
    let body_bounds = body_bounds.when_separated(fill.params.separated_infills);
    let multiline_params = |params: crate::project_slice::group_fills::SurfaceFillParams,
                            reference| MultilineFillParams {
        spacing: params.spacing,
        overlap: 0.0,
        angle: params.angle + std::f32::consts::FRAC_PI_2,
        reference,
        density: (0.01_f64 * f64::from(params.density)) as f32,
        multiline: params.multiline,
        anchor_length: params.anchor_length,
        anchor_length_max: params.anchor_length_max,
        dont_sort: false,
    };
    match pattern {
        SurfaceFillPattern::Configured(ProcessInfillPattern::LateralLattice) => {
            let sweeps = crate::fill::multiline::lateral_lattice_sweeps(
                fill.params.lateral_lattice_angle_1,
                fill.params.lateral_lattice_angle_2,
                z,
            );
            for expolygon in fill.expolygons {
                let reference = body_bounds.for_surface(&expolygon, object_bounds)?.center();
                result.extend(
                    fill_multiline_surface(
                        &expolygon,
                        multiline_params(fill.params, reference),
                        &sweeps,
                        traversal.scale,
                    )
                    .map_err(super::super::transaction::geometry_error)?,
                );
            }
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::LateralHoneycomb) => {
            let (sweeps, density) = crate::fill::multiline::lateral_honeycomb_sweeps(
                fill.params.spacing,
                fill.params.multiline,
                (0.01_f64 * f64::from(fill.params.density)) as f32,
                fill.params.infill_overhang_angle,
                z,
            );
            for expolygon in fill.expolygons {
                let reference = body_bounds.for_surface(&expolygon, object_bounds)?.center();
                let mut params = multiline_params(fill.params, reference);
                params.density = density;
                result.extend(
                    fill_multiline_surface(&expolygon, params, &sweeps, traversal.scale)
                        .map_err(super::super::transaction::geometry_error)?,
                );
            }
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::TpmsD) => {
            super::tpms::append_tpms_d(
                fill,
                traversal,
                (object_index, layer_index, z),
                context.adaptive_fields,
                result,
            )?;
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::TpmsFk) => {
            super::tpms::append_tpms_fk(
                fill,
                traversal,
                (object_index, layer_index, z),
                context.adaptive_fields,
                result,
            )?;
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::SpiralInset) => {
            // Fill.cpp:1593,1646-1679 / FillBase.cpp:134: classic zero-overlap
            // contraction and outside-in spiral chaining.
            let params = crate::fill::FillParams {
                density: (0.01_f64 * f64::from(fill.params.density)) as f32,
                multiline: fill.params.multiline,
                dont_adjust: false,
            };
            let delta = (-0.5 * fill.params.spacing / traversal.scale.factor()) as f32;
            for expolygon in fill.expolygons {
                let mut spacing = fill.params.spacing;
                let domains = offset_expolygon(&expolygon, delta, JoinType::Miter, 3.0)
                    .map_err(super::super::transaction::geometry_error)?;
                for domain in domains {
                    result.extend(
                        crate::fill::spiral_inset::classic(
                            domain,
                            &params,
                            &mut spacing,
                            crate::ProcessSurfaceFillOrder::Default,
                            traversal.scale,
                        )
                        .map_err(super::super::transaction::geometry_error)?,
                    );
                }
            }
        }
        SurfaceFillPattern::Configured(ProcessInfillPattern::Lightning) => {
            // `FillLightning::Filler::_fill_surface_single` — the anchor
            // lines are the tree's convertToLines clipped to the surface
            // (`FillLightning.cpp:17`), same as the emit path.
            let Some(generator) = context.lightning_generator else {
                return Ok(());
            };
            lightning::append(&fill, generator, layer_index, traversal.scale, result)?;
        }
        SurfaceFillPattern::ConcentricInternal => {
            unreachable!("bridge transaction admits only implemented sparse anchoring patterns")
        }
        _ => unreachable!("sparse anchoring dispatch_tail received a head pattern"),
    }
    Ok(())
}
