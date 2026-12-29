use crate::{
    FloatOrPercent, ObjectOptions, ProcessExtraBridgeLayer, RegionOptions, SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, difference_ex,
        difference_ex_with_safety_offset, intersection_ex, intersection_ex_with_safety_offset,
        offset_expolygons, union_expolygons, union_safety_offset_expolygons,
    },
    print::nozzle_diameters::NozzleDiameters,
    project_slice::{
        layers::PlannedLayer,
        perimeters::{
            flow::{FillFlowContext, FillFlowRole, resolve_fill_flow},
            types::PerimeterInputRecord,
        },
        prepare_infill::{
            bridge_over_infill::transaction::geometry_error,
            external_surfaces::PreparedPostExternalSurfaces,
            surface_type_detection::types::PreparedSurfaceTypeRecord,
        },
        region_slices::{RegionSurface, RegionSurfaceKind},
    },
};

struct Cache {
    polygons: Vec<ExPolygon>,
    angle: f64,
    offset: f32,
}

struct RegionZeroFlowContext<'a> {
    layers: &'a [PlannedLayer],
    initial_layer_line_width: FloatOrPercent,
    first_region: &'a RegionOptions,
    object: &'a ObjectOptions,
    nozzles: NozzleDiameters<'a>,
    scale: CoordinateScale,
}

fn shrink_then_expand(polygons: &[ExPolygon], delta: f32) -> Result<Vec<ExPolygon>, ClipperError> {
    let shrunk = offset_expolygons(polygons, -delta, JoinType::Miter, 3.0)?;
    offset_expolygons(&shrunk, delta, JoinType::Miter, 3.0)
}

pub(super) fn prepare(predecessor: &mut PreparedPostExternalSurfaces) -> Result<(), SliceError> {
    let horizontal = &mut predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let scale = traversal.scale;
    let initial_layer_line_width = traversal
        .resolved
        .views
        .full
        .process
        .print
        .initial_layer_line_width;
    let nozzles = traversal
        .resolved
        .nozzle_diameters(&traversal.resolved.applied_filament_map);
    for object_index in 0..horizontal.objects.len() {
        let resolved_object = &traversal.print_object_config(object_index).0.object;
        if !matches!(
            resolved_object.enable_extra_bridge_layer,
            ProcessExtraBridgeLayer::InternalBridgeOnly | ProcessExtraBridgeLayer::ApplyToAll
        ) {
            continue;
        }
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor;
        let (compensated, inputs) = prelude.object.as_parts();
        let (post_regions, _) = compensated.as_parts();
        let (plan, _, regions) = post_regions.as_parts();
        let dims = (plan.layers.len(), regions.len());
        let flow_context = regions.first().map(|region| RegionZeroFlowContext {
            layers: &plan.layers,
            initial_layer_line_width,
            first_region: region.as_parts().1,
            object: resolved_object,
            nozzles,
            scale,
        });
        let caches = collect(
            &horizontal.objects[object_index].records,
            inputs,
            flow_context.as_ref(),
            dims,
        )?;
        apply(
            &mut horizontal.objects[object_index].records,
            &caches,
            dims,
            scale,
        )?;
    }
    Ok(())
}

fn collect(
    records: &[Option<PreparedSurfaceTypeRecord>],
    inputs: &[Option<PerimeterInputRecord>],
    flow_context: Option<&RegionZeroFlowContext<'_>>,
    (layer_count, region_count): (usize, usize),
) -> Result<Vec<Option<Cache>>, SliceError> {
    if layer_count < 2 || region_count == 0 {
        return Ok(Vec::new());
    }
    let flow_context = flow_context.expect("non-empty regions carry region-zero config");
    inputs
        .iter()
        .take(layer_count - 1)
        .enumerate()
        .map(|(layer_index, input)| {
            collect_layer(
                records,
                input.as_ref(),
                flow_context,
                (layer_index, layer_count, region_count),
            )
        })
        .collect()
}

fn collect_layer(
    records: &[Option<PreparedSurfaceTypeRecord>],
    first_region_input: Option<&PerimeterInputRecord>,
    flow_context: &RegionZeroFlowContext<'_>,
    (layer_index, layer_count, region_count): (usize, usize, usize),
) -> Result<Option<Cache>, SliceError> {
    let mut polygons = Vec::new();
    let mut angle = 0.0;
    for region_index in 0..region_count {
        let Some(record) = &records[region_index * layer_count + layer_index] else {
            continue;
        };
        for surface in &record.fill_surfaces {
            let (kind, expolygon, _, _, bridge_angle, _) = surface.as_parts();
            if kind == RegionSurfaceKind::InternalBridge {
                polygons.push(expolygon.clone());
                angle = bridge_angle;
            }
        }
    }
    if polygons.is_empty() {
        return Ok(None);
    }
    // `PrintObject.cpp:4136-4138`: always use Region 0's solid infill flow even
    // when Region 0 has no materialized slice on `layer_index`.
    let layer = &flow_context.layers[layer_index];
    let solid_flow = match first_region_input {
        Some(input) => input.solid_infill_flow,
        None => resolve_fill_flow(
            FillFlowContext::new(
                layer,
                layer.height,
                flow_context.initial_layer_line_width,
                flow_context.first_region,
                flow_context.object,
                flow_context.nozzles,
            ),
            FillFlowRole::Solid,
        )?,
    };
    let offset = solid_flow.scaled_width(flow_context.scale) as f32;
    let polygons = shrink_then_expand(&polygons, offset).map_err(geometry_error)?;
    Ok((!polygons.is_empty()).then_some(Cache {
        polygons,
        angle,
        offset,
    }))
}

fn apply(
    records: &mut [Option<PreparedSurfaceTypeRecord>],
    caches: &[Option<Cache>],
    (layer_count, region_count): (usize, usize),
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    for (layer_index, cache) in caches.iter().enumerate() {
        let Some(cache) = cache else {
            continue;
        };
        let union = union_safety_offset_expolygons(&cache.polygons).map_err(geometry_error)?;
        for region_index in 0..region_count {
            let slot = region_index * layer_count + (layer_index + 1);
            let Some(upper) = &mut records[slot] else {
                continue;
            };
            upper.fill_surfaces = rewrite_surfaces(
                std::mem::take(&mut upper.fill_surfaces),
                &union,
                cache,
                scale,
            )?;
        }
    }
    Ok(())
}

fn rewrite_surfaces(
    surfaces: Vec<RegionSurface>,
    bridge_union: &[ExPolygon],
    cache: &Cache,
    scale: CoordinateScale,
) -> Result<Vec<RegionSurface>, SliceError> {
    let (mut keep_surfaces, internals): (Vec<_>, Vec<_>) = surfaces.into_iter().partition(|s| {
        !matches!(
            s.as_parts().0,
            RegionSurfaceKind::Internal | RegionSurfaceKind::InternalSolid
        )
    });
    let mut next_new_surfaces = Vec::new();
    for surface in internals {
        let is_solid = surface.as_parts().0 == RegionSurfaceKind::InternalSolid;
        let expolygon = surface.as_parts().1;
        let mut overlap =
            intersection_ex_with_safety_offset(std::slice::from_ref(expolygon), bridge_union)
                .and_then(|overlap| shrink_then_expand(&overlap, cache.offset))
                .map_err(geometry_error)?;
        if overlap.is_empty() {
            keep_surfaces.push(surface);
            continue;
        }
        let leftover =
            difference_ex_with_safety_offset(std::slice::from_ref(expolygon), bridge_union)
                .and_then(|leftover| shrink_then_expand(&leftover, cache.offset))
                .map_err(geometry_error)?;
        if is_solid {
            let scaled_epsilon = scale.scaled_delta(1e-4);
            let bridge_grown = offset_expolygons(
                &overlap,
                (2.0 * scaled_epsilon) as f32,
                JoinType::Miter,
                3.0,
            )
            .map_err(geometry_error)?;
            let min_contact = 0.5 * f64::from(cache.offset) * 2.0 * scaled_epsilon;
            let without_overlap =
                difference_ex(std::slice::from_ref(expolygon), &overlap).map_err(geometry_error)?;
            let candidates = difference_ex(&without_overlap, &leftover).map_err(geometry_error)?;
            overlap.extend(contacting_pieces(candidates, &bridge_grown, min_contact)?);
            overlap = union_expolygons(&overlap, &[]).map_err(geometry_error)?;
        }
        next_new_surfaces.extend(overlap.into_iter().map(|expolygon| {
            let mut bridge = surface.clone_with_expolygon(expolygon);
            bridge.retag(RegionSurfaceKind::InternalBridge);
            bridge.set_bridge_angle(cache.angle + std::f64::consts::FRAC_PI_2);
            bridge
        }));
        if !leftover.is_empty() {
            let unified = union_safety_offset_expolygons(&leftover).map_err(geometry_error)?;
            next_new_surfaces.extend(
                unified
                    .into_iter()
                    .map(|expolygon| surface.clone_with_expolygon(expolygon)),
            );
        }
    }
    keep_surfaces.extend(next_new_surfaces);
    Ok(keep_surfaces)
}

fn contacting_pieces(
    pieces: Vec<ExPolygon>,
    bridge_grown: &[ExPolygon],
    min_contact: f64,
) -> Result<Vec<ExPolygon>, SliceError> {
    let mut kept = Vec::new();
    for piece in pieces {
        let contact =
            intersection_ex(std::slice::from_ref(&piece), bridge_grown).map_err(geometry_error)?;
        let area: f64 = contact.iter().map(ExPolygon::area).sum();
        if area > min_contact {
            kept.push(piece);
        }
    }
    Ok(kept)
}
