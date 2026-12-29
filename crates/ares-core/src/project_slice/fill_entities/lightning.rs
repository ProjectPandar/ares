//! `FillLightning.cpp:18–46` converts the layer's trees to lines, rounds
//! branches, expands multiline outlines and clips and connects them.
use crate::project_slice::perimeters::classic::materialize::Polyline3;

use crate::{
    SliceError,
    fill::connect::{FillConnectionParams, connect_infill},
    fill::lightning::generator::Generator,
    geometry::{CoordinateScale, ExPolygon, Polygon, Polyline},
    project_slice::group_fills::{SurfaceFill, SurfaceFillParams},
};

use super::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities};

/// `to_polygons(ExPolygon)` — flatten contour+holes.
fn to_polygons(expolygon: &ExPolygon) -> Vec<Polygon> {
    let mut v = vec![expolygon.contour().clone()];
    v.extend(expolygon.holes().iter().cloned());
    v
}

/// `FillLightning.cpp:36–39` bounds the cut by branch spacing, or by
/// printed width when multiline outlines need to stay joined.
fn smooth_branches(lines: &mut [Polyline], params: &SurfaceFillParams, scale: CoordinateScale) {
    let width = params.spacing / scale.factor() * f64::from(params.multiline);
    let density = (0.01 * f64::from(params.density)) as f32;
    let spacing = width / f64::from(density).max(1.0e-4);
    let max_reach = 0.5 * if params.multiline > 1 { width } else { spacing };
    crate::fill::corner_smoothing::smooth_polylines(
        lines,
        params.smooth_factor,
        crate::fill::corner_smoothing::corner_smoothing_tolerance(params.resolution)
            / scale.factor(),
        max_reach,
    );
}

/// `Fill::fill_surface` with `FillLightning.cpp:18–46`: the printed lines and the anchors of internal
/// bridges (`Layer::generate_sparse_infill_polylines_for_anchoring`, `Fill.cpp`) of one surface.
pub(in crate::project_slice) fn surface_lines(
    surface: &ExPolygon,
    params: &SurfaceFillParams,
    generator: &Generator,
    layer_id: usize,
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, SliceError> {
    // `scaled<coord_t>(0.5 * spacing - overlap)`.
    let line_overlap = scale
        .checked_scale(0.5 * params.spacing - params.overlap)
        .unwrap_or(0);
    let mut polylines = Vec::new();
    // Fill::fill_surface (FillBase.cpp:107) offsets before pattern dispatch.
    let domains = crate::geometry::offset_expolygon(
        surface,
        ((params.overlap - 0.5 * params.spacing) / scale.factor()) as f32,
        crate::geometry::JoinType::Miter,
        3.0,
    )
    .map_err(lightning_error)?;
    for expolygon in &domains {
        let outline = to_polygons(expolygon);
        let mut lines = generator
            .convert_to_lines(layer_id, &outline, line_overlap)
            .map_err(lightning_error)?;
        smooth_branches(&mut lines, params, scale);
        let lines =
            crate::fill::multiline_offset::apply(lines, params.multiline, params.spacing, scale)
                .map_err(lightning_error)?;
        let lines = crate::geometry::intersection_open_polylines(&lines, &outline)
            .map_err(lightning_error)?;
        let lines = crate::fill::join_close_ends::join_cut_outlines(lines, params.multiline, scale);
        // `chain_or_connect_infill` (`FillBase.cpp:1822`) guards
        // `!infill_ordered.empty()` before `connect_infill` — an empty
        // clipped set skips connection entirely.
        if lines.is_empty() {
            continue;
        }
        polylines.extend(
            connect_infill(
                lines,
                expolygon,
                params.spacing,
                FillConnectionParams {
                    anchor_length: params.anchor_length,
                    anchor_length_max: params.anchor_length_max,
                    multiline: params.multiline,
                    dont_sort: false,
                },
                scale,
            )
            .map_err(lightning_error)?,
        );
    }
    Ok(polylines)
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    generator: &Generator,
    fill: &SurfaceFill,
    layer_id: usize,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    for surface in &fill.expolygons {
        let polylines = surface_lines(surface, &fill.params, generator, layer_id, scale)?;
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

fn lightning_error(error: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("lightning infill generation failed: {error:?}"))
}
