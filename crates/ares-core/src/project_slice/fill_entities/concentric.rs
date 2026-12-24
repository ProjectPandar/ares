use crate::{
    ProcessSurfaceFillOrder, SliceError,
    geometry::{
        Coord, CoordinateScale, ExPolygon, JoinType, ThickPolyline,
        intersection_ex_with_safety_offset, offset_expolygon, to_thick_polylines,
    },
    project_slice::{
        group_fills::{SurfaceFill, SurfaceFillParams},
        perimeters::{
            classic::{
                gap_extrusion::{GapFillEntity, variable_width},
                materialize::ExtrusionRole as MaterializedRole,
                shortest_path::reorder_thick_polylines,
            },
            flow::with_spacing,
        },
    },
};

mod finalize;
pub(super) mod generate;

use finalize::finalize_standard_polylines;

use super::{FillExtrusionCollection, FillExtrusionEntity, LayerFillEntities, geometry_error};
use generate::{generate_standard_thick_polylines, generate_thick_polylines};

pub(super) fn append(
    output: &mut LayerFillEntities,
    fill: SurfaceFill,
    layer_height: f64,
    minimum_nozzle_diameter: f64,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let spacing = scale
        .checked_scale(f64::from(fill.params.flow.spacing))
        .ok_or_else(|| SliceError::InvalidInput("concentric spacing is out of range".into()))?;
    if spacing <= 0 {
        return Err(SliceError::InvalidInput(
            "concentric spacing must be positive".into(),
        ));
    }

    let flow_with_spacing = with_spacing(fill.params.flow, fill.params.spacing as f32)?;
    let loop_clipping = fill.params.loop_clipping as f64;
    let no_overlap_boxes: Vec<Option<[i64; 4]>> = fill
        .no_overlap_expolygons
        .iter()
        .map(|exp| polygon_aabb(exp.contour()))
        .collect();
    let build_one = |expolygon: ExPolygon| -> Result<Option<FillExtrusionCollection>, SliceError> {
        let mut polylines = Vec::new();
        for domain in intersect_no_overlap_domains(
            &fill.no_overlap_expolygons,
            &no_overlap_boxes,
            &expolygon,
        )? {
            let generated = generate_thick_polylines(
                domain,
                spacing,
                layer_height,
                minimum_nozzle_diameter,
                scale,
            )?;
            finalize_polylines(&mut polylines, generated, loop_clipping);
        }
        if polylines.is_empty() {
            return Ok(None);
        }
        let entities = variable_width::convert_with_role(
            &polylines,
            flow_with_spacing,
            scale,
            MaterializedRole::SolidInfill,
        )?
        .entities
        .into_iter()
        .map(FillExtrusionEntity::VariableWidth)
        .collect::<Vec<_>>();
        Ok((!entities.is_empty()).then_some(FillExtrusionCollection {
            entities,
            no_sort: true,
        }))
    };

    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if fill.expolygons.len() > 1 {
        use rayon::prelude::*;
        let results: Vec<Result<Option<FillExtrusionCollection>, SliceError>> =
            fill.expolygons.into_par_iter().map(build_one).collect();
        for item in results {
            if let Some(collection) = item? {
                output.collections.push(collection);
            }
        }
        return Ok(());
    }

    for expolygon in fill.expolygons {
        if let Some(collection) = build_one(expolygon)? {
            output.collections.push(collection);
        }
    }
    Ok(())
}

pub(super) fn append_configured(
    output: &mut LayerFillEntities,
    fill: SurfaceFill,
    layer_height: f64,
    minimum_nozzle_diameter: f64,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let spacing = scale
        .checked_scale(fill.params.spacing)
        .ok_or_else(|| SliceError::InvalidInput("concentric spacing is out of range".into()))?;
    let params = fill.params;
    let kind = fill.representative.kind;
    // `FillConcentric::_fill_surface_single` density dispatch
    // (`FillConcentric.cpp:22`): the Arachne variable-width generator runs only
    // at full density; below `density > 0.9999` upstream uses the plain
    // `offset2_ex` ring loop emitting fixed-width `Polyline` entities.
    // Fill.cpp:1283,1479: multiply in double, then narrow the fraction to float.
    let density_fraction = (0.01_f64 * f64::from(params.density)) as f32;
    let sparse = density_fraction <= 0.9999 || params.bridge;
    for expolygon in fill.expolygons {
        if sparse {
            // `Fill::fill_surface` contracts the surface by
            // `scale_(overlap - 0.5*spacing)` before
            // `_fill_surface_single` (`FillBase.cpp:107`) — the sparse
            // ring loop below receives the same shrunk domain as
            // upstream's classic path.
            let generation_domains = offset_expolygon(
                &expolygon,
                ((params.overlap - 0.5 * params.spacing) / scale.factor()) as f32,
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?;
            let materialized_role = match params.extrusion_role {
                crate::ExtrusionRole::TopSolidInfill => MaterializedRole::TopSolidInfill,
                crate::ExtrusionRole::BottomSurface => MaterializedRole::BottomSurface,
                crate::ExtrusionRole::InternalInfill => MaterializedRole::InternalInfill,
                _ => MaterializedRole::SolidInfill,
            };
            let mut entities: Vec<FillExtrusionEntity> = Vec::new();
            for domain in generation_domains {
                entities.extend(sparse_domain_entities(
                    &domain,
                    spacing,
                    &params,
                    (density_fraction, materialized_role, scale),
                )?);
            }
            if entities.is_empty() {
                continue;
            }
            super::gap_residual::append_residual(super::gap_residual::ResidualInput {
                output_entities: &mut entities,
                no_sort: true,
                no_overlap_expolygons: &fill.no_overlap_expolygons,
                params,
                kind,
                expolygon: &expolygon,
                scale,
            })?;
            if !entities.is_empty() {
                output.collections.push(FillExtrusionCollection {
                    entities,
                    no_sort: true,
                });
            }
            continue;
        }
        let generation_domains = offset_expolygon(
            &expolygon,
            ((params.overlap - 0.5 * params.spacing) / scale.factor()) as f32,
            JoinType::Miter,
            3.0,
        )
        .map_err(geometry_error)?;
        let forced_order = params.fill_order != ProcessSurfaceFillOrder::Default;
        let loop_clipping = params.loop_clipping as f64;
        // `FillBase.cpp:152-160` calls `_fill_surface_single` once per
        // offset expolygon, accumulating into one output: rotation seeds
        // reset per expolygon (`FillConcentric.cpp:167`), and after each
        // expolygon's paths are appended and clipped, the default order
        // reorders the whole accumulated output
        // (`FillConcentric.cpp:193-194`).
        let mut polylines = Vec::new();
        for domain in generation_domains {
            let walls = generate_standard_thick_polylines(
                domain,
                spacing,
                layer_height,
                minimum_nozzle_diameter,
                (scale, params.fill_order),
            )?;
            polylines.extend(finalize_standard_polylines(walls, loop_clipping));
            if !forced_order {
                reorder_thick_polylines(&mut polylines);
            }
        }
        if polylines.is_empty() {
            continue;
        }
        let materialized_role = match params.extrusion_role {
            crate::ExtrusionRole::TopSolidInfill => MaterializedRole::TopSolidInfill,
            crate::ExtrusionRole::BottomSurface => MaterializedRole::BottomSurface,
            _ => MaterializedRole::SolidInfill,
        };
        let mut entities = variable_width::convert_with_role(
            &polylines,
            with_spacing(params.flow, params.spacing as f32)?,
            scale,
            materialized_role,
        )?
        .entities
        .into_iter()
        .map(|mut entity| {
            if forced_order && let GapFillEntity::Path(path) = &mut entity {
                path.can_reverse = false;
            }
            FillExtrusionEntity::VariableWidth(entity)
        })
        .collect::<Vec<_>>();
        super::gap_residual::append_residual(super::gap_residual::ResidualInput {
            output_entities: &mut entities,
            no_sort: true,
            no_overlap_expolygons: &fill.no_overlap_expolygons,
            params,
            kind,
            expolygon: &expolygon,
            scale,
        })?;
        if !entities.is_empty() {
            output.collections.push(FillExtrusionCollection {
                entities,
                no_sort: true,
            });
        }
    }
    Ok(())
}

fn sparse_domain_entities(
    domain: &ExPolygon,
    spacing: Coord,
    params: &SurfaceFillParams,
    (density_fraction, materialized_role, scale): (f32, MaterializedRole, CoordinateScale),
) -> Result<Vec<FillExtrusionEntity>, SliceError> {
    let polylines = crate::fill::concentric_sparse::fill_concentric_sparse(
        domain,
        params.spacing,
        (
            &crate::fill::FillParams {
                density: density_fraction,
                multiline: params.multiline,
                dont_adjust: false,
            },
            params.smooth_factor,
            params.resolution,
            params.fill_order,
        ),
        params.loop_clipping,
        scale,
    )
    .map_err(geometry_error)?;
    // FillBase.cpp:207-209 / VariableWidth.cpp:228-244: the thick-line
    // fallback converts the constant-width rings through variable_width,
    // which wraps closed runs in ExtrusionLoop and leaves open runs as
    // ExtrusionPath.
    let thick = to_thick_polylines(polylines, spacing as f64);
    let keep_order = params.fill_order != ProcessSurfaceFillOrder::Default;
    Ok(
        variable_width::convert_with_role(&thick, params.flow, scale, materialized_role)?
            .entities
            .into_iter()
            .map(|entity| materialize_sparse_entity(entity, params.flow_ratio, keep_order))
            .collect(),
    )
}

fn materialize_sparse_entity(
    mut entity: GapFillEntity,
    flow_ratio: f64,
    keep_order: bool,
) -> FillExtrusionEntity {
    if flow_ratio != 1.0 {
        match &mut entity {
            GapFillEntity::Path(path) => path.mm3_per_mm *= flow_ratio,
            GapFillEntity::Loop(paths) => {
                for path in paths {
                    path.mm3_per_mm *= flow_ratio;
                }
            }
        }
    }
    if keep_order && let GapFillEntity::Path(path) = &mut entity {
        path.can_reverse = false;
    }
    FillExtrusionEntity::VariableWidth(entity)
}

fn polygon_aabb(polygon: &crate::geometry::Polygon) -> Option<[i64; 4]> {
    let points = polygon.points();
    let first = *points.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x(), first.y(), first.x(), first.y());
    for &p in &points[1..] {
        min_x = min_x.min(p.x());
        min_y = min_y.min(p.y());
        max_x = max_x.max(p.x());
        max_y = max_y.max(p.y());
    }
    Some([min_x, min_y, max_x, max_y])
}

fn intersect_no_overlap_domains(
    no_overlap: &[ExPolygon],
    no_overlap_boxes: &[Option<[i64; 4]>],
    expolygon: &ExPolygon,
) -> Result<Vec<ExPolygon>, SliceError> {
    let Some(eb) = polygon_aabb(expolygon.contour()) else {
        return Ok(Vec::new());
    };
    let padded = [
        eb[0].saturating_sub(32),
        eb[1].saturating_sub(32),
        eb[2].saturating_add(32),
        eb[3].saturating_add(32),
    ];
    let any_overlap = no_overlap_boxes
        .iter()
        .flatten()
        .any(|b| b[0] <= padded[2] && b[2] >= padded[0] && b[1] <= padded[3] && b[3] >= padded[1]);
    if !any_overlap {
        return Ok(Vec::new());
    }
    intersection_ex_with_safety_offset(no_overlap, std::slice::from_ref(expolygon))
        .map_err(geometry_error)
}

fn finalize_polylines(
    polylines: &mut Vec<ThickPolyline>,
    generated: Vec<(ThickPolyline, bool)>,
    loop_clipping: f64,
) {
    let first_polyline = polylines.len();
    for (mut polyline, is_closed) in generated {
        // `FillConcentricInternal.cpp:55`: gate on ExtrusionLine::is_closed
        // before the closed-shape checks.
        if is_closed
            && polyline.points.first() == polyline.points.last()
            && polyline.width.first() == polyline.width.last()
        {
            polyline.points.pop();
            let start = finalize::nearest_to_origin(&polyline.points);
            polyline.points.push(polyline.points[0]);
            polyline.start_at_index(start);
        }
        polylines.push(polyline);
    }
    let mut write_index = first_polyline;
    for read_index in first_polyline..polylines.len() {
        polylines[read_index].clip_end(loop_clipping);
        if polylines[read_index].points.len() >= 2 {
            polylines.swap(write_index, read_index);
            write_index += 1;
        }
    }
    polylines.truncate(write_index);
    reorder_thick_polylines(polylines);
}
