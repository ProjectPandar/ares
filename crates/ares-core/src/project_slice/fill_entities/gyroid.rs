//! Gyroid sparse infill (`FillGyroid.cpp:311-403`): regular, continuous
//! adaptive, and `SteppedShells`.
use crate::project_slice::perimeters::classic::materialize::Polyline3;

use crate::{
    ProcessAdaptiveInfillMode, SliceError,
    fill::{
        adaptive_infill_field::{
            AdaptiveInfillField, AdaptiveInfillFields,
            shells::{ShellFillSpec, fill_adaptive_infill_shells},
            tpms::{AdaptiveTpmsFillParams, AdaptiveTpmsPattern, fill_adaptive_tpms_component},
        },
        gyroid::{GyroidFillParams, fill_component},
    },
    geometry::{CoordinateScale, ExPolygon, Polyline},
    project_slice::{group_fills::SurfaceFill, prepare_infill::external_surfaces::LayerBodyBounds},
};

use super::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities};

fn append_component(
    component: &ExPolygon,
    mode: ProcessAdaptiveInfillMode,
    adaptive_field: Option<&AdaptiveInfillField>,
    (params, adaptive): (GyroidFillParams, AdaptiveTpmsFillParams),
    (scale, output): (CoordinateScale, &mut Vec<Polyline>),
) -> Result<(), SliceError> {
    if mode == ProcessAdaptiveInfillMode::SteppedShells
        && let Some(field) = adaptive_field
    {
        let spec = ShellFillSpec {
            z: adaptive.z - 0.5 * adaptive.layer_height,
            spacing: params.spacing,
            surface_density: adaptive.density,
            interior_density: adaptive.interior_density,
            gradient: adaptive.gradient,
        };
        return fill_adaptive_infill_shells(
            field,
            component,
            spec,
            scale,
            |shell_density, part| {
                let mut shell_params = params;
                shell_params.density = shell_density;
                output.extend(fill_component(part, shell_params, scale)?);
                Ok(())
            },
        )
        .map_err(gyroid_error);
    }
    if mode != ProcessAdaptiveInfillMode::Disabled
        && let Some(field) = adaptive_field
    {
        output.extend(
            fill_adaptive_tpms_component(
                component,
                AdaptiveTpmsPattern::Gyroid,
                adaptive,
                field,
                scale,
            )
            .map_err(gyroid_error)?,
        );
    } else {
        output.extend(fill_component(component, params, scale).map_err(gyroid_error)?);
    }
    Ok(())
}

pub(in crate::project_slice) fn polylines(
    fill: &SurfaceFill,
    (print_z, layer_height): (f64, f64),
    adaptive_field: Option<&AdaptiveInfillField>,
    (scale, body_bounds): (CoordinateScale, LayerBodyBounds<'_>),
) -> Result<Vec<Polyline>, SliceError> {
    polylines_for_expolygons(
        &fill.expolygons,
        fill,
        (print_z, layer_height),
        adaptive_field,
        (scale, body_bounds),
    )
}

fn polylines_for_expolygons(
    expolygons: &[ExPolygon],
    fill: &SurfaceFill,
    (print_z, layer_height): (f64, f64),
    adaptive_field: Option<&AdaptiveInfillField>,
    (scale, body_bounds): (CoordinateScale, LayerBodyBounds<'_>),
) -> Result<Vec<Polyline>, SliceError> {
    let density = (0.01_f64 * f64::from(fill.params.density)) as f32;
    let interior_density =
        (0.01_f64 * f64::from(fill.params.adaptive_infill_interior_density)) as f32;
    let base_params = GyroidFillParams {
        z: print_z,
        spacing: fill.params.spacing,
        angle: fill.params.angle,
        density,
        multiline: fill.params.multiline,
        layer_height: layer_height as f32,
        gyroid_optimized: fill.params.gyroid_optimized,
        anchor_length: fill.params.anchor_length,
        anchor_length_max: fill.params.anchor_length_max,
        dont_sort: false,
    };
    let adaptive_params = AdaptiveTpmsFillParams {
        z: print_z,
        spacing: fill.params.spacing,
        angle: fill.params.angle,
        density,
        interior_density,
        gradient: fill.params.adaptive_infill_gradient,
        multiline: fill.params.multiline,
        layer_height,
        anchor_length: fill.params.anchor_length,
        anchor_length_max: fill.params.anchor_length_max,
        dont_sort: false,
    };
    let delta = ((fill.params.overlap - 0.5 * fill.params.spacing) / scale.factor()) as f32;
    let body_bounds = body_bounds.when_separated(fill.params.separated_infills);
    let mut polylines = Vec::new();
    for expolygon in expolygons {
        super::origin_aligned::fill_surface(
            expolygon,
            body_bounds,
            delta,
            &mut polylines,
            |component, output| {
                append_component(
                    component,
                    fill.params.adaptive_infill_mode,
                    adaptive_field,
                    (base_params, adaptive_params),
                    (scale, output),
                )
            },
        )?;
    }
    Ok(polylines)
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    mut fill: SurfaceFill,
    (print_z, layer_height): (f64, f64),
    adaptive_fields: &AdaptiveInfillFields,
    frame: (CoordinateScale, LayerBodyBounds<'_>),
) -> Result<(), SliceError> {
    let (scale, _) = frame;
    let adaptive_field = adaptive_fields.get(fill.params.adaptive_infill_mode);
    let expolygons = std::mem::take(&mut fill.expolygons);
    for expolygon in expolygons {
        let polylines = polylines_for_expolygons(
            std::slice::from_ref(&expolygon),
            &fill,
            (print_z, layer_height),
            adaptive_field,
            frame,
        )?;
        if polylines.is_empty() {
            continue;
        }
        let polylines = super::join_close_ends::join(
            polylines,
            fill.params.extrusion_role,
            fill.params.spacing,
            (false, true),
            scale,
        );
        let flow = super::materialized_flow(fill.params, fill.params.spacing as f32)?;
        output.collections.push(FillExtrusionCollection {
            entities: polylines
                .into_iter()
                .map(|polyline| {
                    FillExtrusionEntity::Path(FillExtrusionPath {
                        polyline: Polyline3::from_xy(polyline, Vec::new()),
                        z_contoured: false,
                        role: fill.params.extrusion_role,
                        mm3_per_mm: flow.mm3_per_mm,
                        width: flow.width,
                        height: flow.height,
                    })
                })
                .collect(),
            no_sort: false,
        });
    }
    Ok(())
}

fn gyroid_error(error: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("gyroid infill generation failed: {error:?}"))
}
