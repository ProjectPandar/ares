//! `PrintObject::combine_infill` (`PrintObject.cpp:4965-5105`).

use crate::{
    CancelToken, FloatOrPercent, ProcessInfillPattern, RegionOptions, SliceError,
    geometry::{
        CoordinateScale, ExPolygon, JoinType, Polygon, difference_ex_polygons, intersection_ex,
        intersection_ex_polygons, offset_expolygon_refs_paths,
    },
    print::nozzle_diameters::NozzleDiameters,
    project_slice::{
        perimeters::{
            classic::traversal::PostClassicTraversalPrintObject,
            types::{Flow, PerimeterFlows},
        },
        prepare_infill::surface_type_detection::{
            PreparedSurfaceTypeObject, types::PreparedSurfaceTypeRecord,
        },
        region_slices::{RegionSurface, RegionSurfaceKind},
    },
};

const EPSILON: f64 = 1.0e-4;

#[derive(Clone)]
struct LayerConfig {
    active: bool,
    kind: RegionSurfaceKind,
    pattern: ProcessInfillPattern,
    maximum_height: f64,
    area_threshold: f64,
    layer_id: usize,
    layer_height: f64,
    flows: Option<PerimeterFlows>,
}

struct CombinedGeometry<'a> {
    kind: RegionSurfaceKind,
    intersection: &'a [ExPolygon],
    clearance: &'a [Polygon],
    thickness: f64,
    layers: u16,
}

pub(super) fn apply(
    object: &mut PreparedSurfaceTypeObject,
    traversal: &PostClassicTraversalPrintObject,
    nozzles: NozzleDiameters<'_>,
    scale: CoordinateScale,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    cancel.check()?;
    let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
    let (post_regions, _) = prelude.object.object.as_parts();
    let (plan, _, regions) = post_regions.as_parts();
    if regions.iter().all(|region| {
        let options = region.as_parts().1;
        !options.infill_combination.0 || options.sparse_infill_density.0 == 0.0
    }) {
        return Ok(());
    }
    let layer_count = plan.layers.len();
    if layer_count == 0 {
        return Ok(());
    }
    let configs = layer_configs(traversal, nozzles, scale)?;
    crate::parallel::par_chunks_mut_try(
        &mut object.records,
        layer_count,
        cancel,
        |start, records| {
            let configs = &configs[start..start + records.len()];
            let groups = groups(configs);
            let mut slices = Vec::new();
            let mut tail = records;
            let mut cursor = 0usize;
            for (top, count) in groups
                .into_iter()
                .enumerate()
                .filter(|(_, count)| *count > 1)
            {
                let bottom = top + 1 - count;
                let (_, rest) = tail.split_at_mut(bottom - cursor);
                let (group_records, rest) = rest.split_at_mut(count);
                slices.push((bottom, count, group_records));
                tail = rest;
                cursor = top + 1;
            }
            crate::parallel::par_for_each_mut_try(
                &mut slices,
                cancel,
                |_, (bottom, count, group_records)| {
                    combine_group(
                        group_records,
                        &configs[*bottom..*bottom + *count],
                        *count,
                        scale,
                    )
                },
            )
        },
    )
}

fn layer_configs(
    traversal: &PostClassicTraversalPrintObject,
    nozzles: NozzleDiameters<'_>,
    scale: CoordinateScale,
) -> Result<Vec<LayerConfig>, SliceError> {
    let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
    let (post_regions, _) = prelude.object.object.as_parts();
    let (plan, _, regions) = post_regions.as_parts();
    let layer_count = plan.layers.len();
    prelude
        .object
        .records
        .iter()
        .enumerate()
        .map(|(index, input)| {
            let fallback_options = regions[index / layer_count].as_parts().1;
            let options = input.as_ref().map_or(fallback_options, |input| {
                prelude.object.region_options(input)
            });
            let kind = if (options.sparse_infill_density.0 - 100.0).abs() < EPSILON {
                RegionSurfaceKind::InternalSolid
            } else {
                RegionSurfaceKind::Internal
            };
            let pattern = if kind == RegionSurfaceKind::InternalSolid {
                options.internal_solid_infill_pattern
            } else {
                options.sparse_infill_pattern
            };
            let nozzle = nozzles
                .for_filament(options.sparse_infill_filament_id.0)
                .min(nozzles.for_filament(options.internal_solid_filament_id.0));
            let configured = absolute_height(options, nozzle);
            let maximum_height = if configured > 0.0 {
                configured.min(nozzle)
            } else {
                nozzle
            };
            let planned = &plan.layers[index % layer_count];
            let (layer_id, layer_height, flows, area_threshold) = match input {
                Some(input) => (
                    input.layer_id,
                    input.layer_height,
                    Some(PerimeterFlows {
                        perimeter_flow: input.perimeter_flow,
                        ext_perimeter_flow: input.ext_perimeter_flow,
                        overhang_flow: input.overhang_flow,
                        solid_infill_flow: input.solid_infill_flow,
                    }),
                    infill_area_threshold(input.solid_infill_flow, scale),
                ),
                None => (planned.id, planned.height, None, 0.0),
            };
            Ok(LayerConfig {
                active: options.infill_combination.0 && options.sparse_infill_density.0 != 0.0,
                kind,
                pattern,
                maximum_height,
                area_threshold,
                layer_id,
                layer_height,
                flows,
            })
        })
        .collect()
}

fn absolute_height(options: &RegionOptions, nozzle: f64) -> f64 {
    match options.infill_combination_max_layer_height {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(value) => value.0 * 0.01 * nozzle,
    }
}

/// `LayerRegion::infill_area_threshold` (`LayerRegion.cpp:975-979`):
/// `flow(frSolidInfill).scaled_spacing()` squared.
fn infill_area_threshold(solid_infill_flow: Flow, scale: CoordinateScale) -> f64 {
    let spacing = (f64::from(solid_infill_flow.spacing) / scale.factor()) as i64 as f64;
    spacing * spacing
}

fn groups(configs: &[LayerConfig]) -> Vec<usize> {
    let mut output = vec![0; configs.len()];
    let mut current_height = 0.0;
    let mut count = 0;
    for (index, config) in configs.iter().enumerate() {
        if config.layer_id == 0 {
            continue;
        }
        if !config.active {
            current_height = 0.0;
            count = 0;
            continue;
        }
        if current_height + config.layer_height >= config.maximum_height + EPSILON {
            if index > 0 {
                output[index - 1] = count;
            }
            current_height = 0.0;
            count = 0;
        }
        current_height += config.layer_height;
        count += 1;
    }
    if let Some(last) = output.last_mut() {
        *last = count;
    }
    output
}

fn combine_group(
    records: &mut [Option<PreparedSurfaceTypeRecord>],
    configs: &[LayerConfig],
    count: usize,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let top = count - 1;
    let Some(top_flows) = configs[top].flows else {
        return Ok(());
    };
    if configs[..top].iter().any(|config| config.flows.is_none()) {
        return Ok(());
    }
    let kind = configs[top].kind;
    let mut intersection = surfaces_of_kind(record(records, 0), kind);
    for index in 1..=top {
        intersection = intersection_ex(
            &surfaces_of_kind(record(records, index), kind),
            &intersection,
        )
        .map_err(geometry_error)?;
    }
    let threshold = configs[0].area_threshold;
    if threshold > 0.0 {
        intersection.retain(|expolygon| expolygon.area() > threshold);
    }
    if intersection.is_empty() {
        return Ok(());
    }
    let factor = if clearance_pattern(configs[top].pattern) {
        1.5
    } else {
        0.5
    };
    let clearance_offset = 0.5_f32 * top_flows.perimeter_flow.scaled_width(scale) as f32
        + factor * top_flows.solid_infill_flow.scaled_width(scale) as f32;
    let mut clearance = Vec::new();
    for expolygon in &intersection {
        clearance.extend(
            offset_expolygon_refs_paths(
                std::slice::from_ref(&expolygon),
                clearance_offset,
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?,
        );
    }
    let thickness = configs
        .iter()
        .map(|config| config.layer_height)
        .sum::<f64>();
    let geometry = CombinedGeometry {
        kind,
        intersection: &intersection,
        clearance: &clearance,
        thickness,
        layers: u16::try_from(count).unwrap_or(u16::MAX),
    };
    for index in 0..=top {
        rewrite_layer(record_mut(records, index), &geometry, index == top)?;
    }
    Ok(())
}

fn rewrite_layer(
    record: &mut PreparedSurfaceTypeRecord,
    geometry: &CombinedGeometry<'_>,
    top: bool,
) -> Result<(), SliceError> {
    let mut retained = Vec::new();
    let mut internal = Vec::new();
    for surface in std::mem::take(&mut record.fill_surfaces) {
        if surface.as_parts().0 == geometry.kind {
            internal.push(surface.into_parts().1);
        } else {
            retained.push(surface);
        }
    }
    retained.extend(
        difference_ex_polygons(&internal, geometry.clearance)
            .map_err(geometry_error)?
            .into_iter()
            .map(|expolygon| RegionSurface::new(geometry.kind, expolygon)),
    );
    if top {
        retained.extend(geometry.intersection.iter().cloned().map(|expolygon| {
            let mut surface = RegionSurface::new(geometry.kind, expolygon);
            surface.set_thickness(geometry.thickness);
            surface.set_thickness_layers(geometry.layers);
            surface
        }));
    } else {
        retained.extend(
            intersection_ex_polygons(&internal, geometry.clearance)
                .map_err(geometry_error)?
                .into_iter()
                .map(|expolygon| RegionSurface::new(RegionSurfaceKind::InternalVoid, expolygon)),
        );
    }
    record.fill_surfaces = retained;
    Ok(())
}

fn surfaces_of_kind(record: &PreparedSurfaceTypeRecord, kind: RegionSurfaceKind) -> Vec<ExPolygon> {
    record
        .fill_surfaces
        .iter()
        .filter(|surface| surface.as_parts().0 == kind)
        .map(|surface| surface.as_parts().1.clone())
        .collect()
}

fn record(
    records: &[Option<PreparedSurfaceTypeRecord>],
    index: usize,
) -> &PreparedSurfaceTypeRecord {
    records[index]
        .as_ref()
        .expect("combined layer has a fill record")
}

fn record_mut(
    records: &mut [Option<PreparedSurfaceTypeRecord>],
    index: usize,
) -> &mut PreparedSurfaceTypeRecord {
    records[index]
        .as_mut()
        .expect("combined layer has a fill record")
}

fn clearance_pattern(pattern: ProcessInfillPattern) -> bool {
    matches!(
        pattern,
        ProcessInfillPattern::Rectilinear
            | ProcessInfillPattern::Monotonic
            | ProcessInfillPattern::Grid
            | ProcessInfillPattern::LateralLattice
            | ProcessInfillPattern::Line
            | ProcessInfillPattern::Honeycomb
            | ProcessInfillPattern::LateralHoneycomb
    )
}

fn geometry_error(error: crate::geometry::ClipperError) -> SliceError {
    match error {
        crate::geometry::ClipperError::CoordinateOutOfRange => SliceError::InvalidInput(
            "combined-infill coordinate is outside the supported Clipper range".to_owned(),
        ),
    }
}
