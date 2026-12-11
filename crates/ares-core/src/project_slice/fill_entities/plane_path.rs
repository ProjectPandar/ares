use crate::project_slice::perimeters::classic::materialize::Polyline3;
use crate::{
    ExtrusionRole, ProcessCenterOfSurfacePattern, ProcessInfillPattern, SliceError,
    fill::plane_path::{PlanePathFillParams, PlanePathPattern, fill_surface},
    geometry::{BoundingBox, CoordinateScale, ExPolygon, Polyline},
    project_slice::{
        group_fills::{SurfaceFill, SurfaceFillParams},
        prepare_infill::external_surfaces::LayerBodyBounds,
    },
};

use super::{
    FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities,
    geometry_error,
};

/// Surface entry retains the real extrusion role for beta
/// `FillPlanePath.cpp:96`; non-sparse fills use their snug surface bounds.
pub(super) fn expolygon_polylines(
    expolygon: &ExPolygon,
    pattern: PlanePathPattern,
    params: SurfaceFillParams,
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, SliceError> {
    let fill_params = PlanePathFillParams {
        sparse: params.extrusion_role == crate::ExtrusionRole::InternalInfill,
        centering: ProcessCenterOfSurfacePattern::EachSurface,
        spacing: params.spacing,
        overlap: params.overlap,
        density: (0.01_f64 * f64::from(params.density)) as f32,
        angle: params.angle,
        multiline: params.multiline,
        resolution: 0.0125,
        smooth_factor: params.smooth_factor,
        anchor_length: params.anchor_length,
        anchor_length_max: params.anchor_length_max,
        object_bounding_box: BoundingBox::from_expolygon(expolygon)
            .expect("expolygon contour is non-empty by invariant"),
        calibration_order: false,
        fill_order: params.fill_order,
    };
    fill_surface(expolygon, pattern, fill_params, scale)
        .map(|components| components.into_iter().flatten().collect())
        .map_err(geometry_error)
}

pub(super) fn append(
    output: &mut LayerFillEntities,
    fill: SurfaceFill,
    pattern: ProcessInfillPattern,
    (object_bounding_box, body_bounds): (BoundingBox, LayerBodyBounds<'_>),
    (resolution, calibration_order, scale): (f64, bool, CoordinateScale),
) -> Result<(), SliceError> {
    let pattern = match pattern {
        ProcessInfillPattern::HilbertCurve => PlanePathPattern::HilbertCurve,
        ProcessInfillPattern::ArchimedeanChords => PlanePathPattern::ArchimedeanChords,
        ProcessInfillPattern::OctagramSpiral => PlanePathPattern::OctagramSpiral,
        _ => unreachable!("plane-path dispatch only receives its three source patterns"),
    };
    let params = fill.params;
    let density = (0.01 * f64::from(params.density)) as f32;
    let centering = if matches!(
        params.extrusion_role,
        ExtrusionRole::TopSolidInfill | ExtrusionRole::BottomSurface
    ) {
        params.center_of_surface_pattern
    } else {
        ProcessCenterOfSurfacePattern::EachSurface
    };
    let fill_params = PlanePathFillParams {
        sparse: params.extrusion_role == crate::ExtrusionRole::InternalInfill,
        centering,
        spacing: params.spacing,
        overlap: params.overlap,
        density,
        angle: params.angle,
        multiline: params.multiline,
        resolution,
        smooth_factor: params.smooth_factor,
        anchor_length: params.anchor_length,
        anchor_length_max: params.anchor_length_max,
        object_bounding_box,
        calibration_order: calibration_order
            && params.fill_order == crate::ProcessSurfaceFillOrder::Default
            && params.extrusion_role == ExtrusionRole::TopSolidInfill,
        fill_order: params.fill_order,
    };
    let no_overlap_expolygons = fill.no_overlap_expolygons;
    let fill_kind = fill.representative.kind;
    let per_model = centering == ProcessCenterOfSurfacePattern::EachModel
        && matches!(
            pattern,
            PlanePathPattern::ArchimedeanChords | PlanePathPattern::OctagramSpiral
        );

    for expolygon in fill.expolygons {
        let mut fill_params = fill_params;
        if params.separated_infills || per_model {
            fill_params.object_bounding_box =
                body_bounds.for_surface(&expolygon, object_bounding_box)?;
        }
        let components =
            fill_surface(&expolygon, pattern, fill_params, scale).map_err(geometry_error)?;
        let polylines = components.into_iter().flatten().collect::<Vec<_>>();
        if polylines.is_empty() {
            continue;
        }

        let polylines = super::join_close_ends::join(
            polylines,
            params.extrusion_role,
            params.spacing,
            (fill_params.calibration_order, true),
            scale,
        );
        let flow = super::materialized_flow(params, params.spacing as f32)?;
        let mut entities = polylines
            .into_iter()
            .map(|polyline| {
                FillExtrusionEntity::Path(FillExtrusionPath {
                    polyline: Polyline3::from_xy(polyline, Vec::new()),
                    z_contoured: false,
                    role: params.extrusion_role,
                    mm3_per_mm: flow.mm3_per_mm,
                    width: flow.width,
                    height: flow.height,
                })
            })
            .collect::<Vec<_>>();
        super::gap_residual::append_residual(super::gap_residual::ResidualInput {
            output_entities: &mut entities,
            no_sort: fill_params.calibration_order,
            no_overlap_expolygons: &no_overlap_expolygons,
            params,
            kind: fill_kind,
            expolygon: &expolygon,
            scale,
        })?;
        output.collections.push(FillExtrusionCollection {
            entities,
            no_sort: fill_params.calibration_order,
        });
    }
    Ok(())
}
