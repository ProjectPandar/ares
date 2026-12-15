//! Stars sparse infill — `FillStars::fill_surface`
//! (`FillRectilinear.cpp:3487-3504`): three 60° scanline families; the third
//! is shifted by `(3/2) * spacing * multiline / density` so the stars nest.
//!
//! Count1 keeps `fill_surface_by_multilines`; count>1 uses mode2
//! `fill_surface_trapezoidal` (`FillRectilinear.cpp:3487-3505`).
use crate::project_slice::perimeters::classic::materialize::Polyline3;

use crate::{
    SliceError,
    fill::multiline::{MultilineFillParams, fill_surface},
    geometry::{BoundingBox, CoordinateScale},
    project_slice::{group_fills::SurfaceFill, prepare_infill::external_surfaces::LayerBodyBounds},
};

use super::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities};

#[derive(Clone, Copy)]
pub(in crate::project_slice) struct LayerGeometry {
    pub(in crate::project_slice) layer_id: usize,
}

pub(in crate::project_slice) fn polylines(
    fill: &SurfaceFill,
    scale: CoordinateScale,
    (object_bounds, body_bounds): (BoundingBox, LayerBodyBounds<'_>),
    geometry: LayerGeometry,
) -> Result<Vec<crate::geometry::Polyline>, SliceError> {
    let density = (0.01_f64 * f64::from(fill.params.density)) as f32;
    let sweeps =
        crate::fill::multiline::stars_sweeps(fill.params.spacing, fill.params.multiline, density);
    let body_bounds = body_bounds.when_separated(fill.params.separated_infills);
    let mut polylines = Vec::new();
    for expolygon in &fill.expolygons {
        let reference = body_bounds.for_surface(expolygon, object_bounds)?.center();
        let params = MultilineFillParams {
            spacing: fill.params.spacing,
            overlap: fill.params.overlap,
            angle: fill.params.angle + std::f32::consts::FRAC_PI_2,
            reference,
            density,
            multiline: fill.params.multiline,
            anchor_length: fill.params.anchor_length,
            anchor_length_max: fill.params.anchor_length_max,
            dont_sort: false,
        };
        let lines = if params.multiline > 1 {
            crate::fill::stars_trapezoidal::fill_surface(
                expolygon,
                params,
                crate::fill::stars_trapezoidal::SurfaceGeometry {
                    layer_id: geometry.layer_id,
                    thickness_layers: fill.representative.thickness_layers,
                    smooth_factor: fill.params.smooth_factor,
                    resolution: fill.params.resolution,
                },
                scale,
            )
        } else {
            fill_surface(expolygon, params, &sweeps, scale)
        };
        polylines.extend(lines.map_err(stars_error)?);
    }
    Ok(polylines)
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    mut fill: SurfaceFill,
    scale: CoordinateScale,
    bounds: (BoundingBox, LayerBodyBounds<'_>),
    geometry: LayerGeometry,
) -> Result<(), SliceError> {
    let expolygons = std::mem::take(&mut fill.expolygons);
    for expolygon in expolygons {
        fill.expolygons = vec![expolygon];
        let polylines = polylines(&fill, scale, bounds, geometry)?;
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

fn stars_error(error: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("stars infill generation failed: {error:?}"))
}
