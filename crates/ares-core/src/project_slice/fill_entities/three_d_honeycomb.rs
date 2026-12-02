use crate::project_slice::perimeters::classic::materialize::Polyline3;
use crate::{
    SliceError,
    fill::three_d_honeycomb::{Params, fill_surface},
    geometry::{CoordinateScale, Point},
    project_slice::group_fills::SurfaceFill,
};

use super::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities};

pub(super) fn polylines(
    fill: &SurfaceFill,
    print_z: f64,
    layer_height: f64,
    scale: CoordinateScale,
    origin: Point,
) -> Result<Vec<crate::geometry::Polyline>, SliceError> {
    let params = Params {
        origin,
        z: print_z,
        layer_height,
        thickness_layers: fill.representative.thickness_layers,
        complete_top: fill.params.infill_complete_top,
        smooth_factor: fill.params.smooth_factor,
        resolution: fill.params.resolution,
        spacing: fill.params.spacing,
        overlap: fill.params.overlap,
        angle: fill.params.angle,
        density: (0.01_f64 * f64::from(fill.params.density)) as f32,
        multiline: fill.params.multiline,
        anchor_length: fill.params.anchor_length,
        anchor_length_max: fill.params.anchor_length_max,
        dont_sort: false,
    };
    let mut polylines = Vec::new();
    for expolygon in &fill.expolygons {
        polylines.extend(fill_surface(expolygon, params, scale).map_err(|error| {
            SliceError::InvalidInput(format!("3D honeycomb failed: {error:?}"))
        })?);
    }
    Ok(polylines)
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    mut fill: SurfaceFill,
    layer: &crate::project_slice::layers::PlannedLayer,
    scale: CoordinateScale,
    (object_bounds, body_bounds): super::types::FillBounds<'_>,
) -> Result<(), SliceError> {
    let expolygons = std::mem::take(&mut fill.expolygons);
    for expolygon in expolygons {
        let origin = body_bounds.for_surface(&expolygon, object_bounds)?.center();
        fill.expolygons = vec![expolygon];
        let polylines = polylines(&fill, layer.print_z, layer.height, scale, origin)?;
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
