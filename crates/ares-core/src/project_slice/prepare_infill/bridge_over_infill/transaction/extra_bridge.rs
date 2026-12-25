use crate::{
    ProcessExtraBridgeLayer, SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, difference_ex_with_safety_offset,
        intersection_ex_with_safety_offset, offset_expolygons, union_safety_offset_expolygons,
    },
    project_slice::{
        perimeters::types::PerimeterInputRecord,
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

fn shrink_then_expand(polygons: &[ExPolygon], delta: f32) -> Result<Vec<ExPolygon>, ClipperError> {
    let shrunk = offset_expolygons(polygons, -delta, JoinType::Miter, 3.0)?;
    offset_expolygons(&shrunk, delta, JoinType::Miter, 3.0)
}

pub(super) fn prepare(predecessor: &mut PreparedPostExternalSurfaces) -> Result<(), SliceError> {
    let horizontal = &mut predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let scale = traversal.scale;
    for object_index in 0..horizontal.objects.len() {
        if !matches!(
            traversal
                .print_object_config(object_index)
                .0
                .object
                .enable_extra_bridge_layer,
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
        let caches = collect(
            &horizontal.objects[object_index].records,
            inputs,
            dims,
            scale,
        )?;
        apply(&mut horizontal.objects[object_index].records, &caches, dims)?;
    }
    Ok(())
}

fn collect(
    records: &[Option<PreparedSurfaceTypeRecord>],
    inputs: &[Option<PerimeterInputRecord>],
    (layer_count, region_count): (usize, usize),
    scale: CoordinateScale,
) -> Result<Vec<Option<Cache>>, SliceError> {
    if layer_count < 2 || region_count == 0 {
        return Ok(Vec::new());
    }
    inputs
        .iter()
        .take(layer_count - 1)
        .enumerate()
        .map(|(layer_index, input)| {
            collect_layer(
                records,
                input.as_ref(),
                (layer_index, layer_count, region_count),
                scale,
            )
        })
        .collect()
}

fn collect_layer(
    records: &[Option<PreparedSurfaceTypeRecord>],
    first_region_input: Option<&PerimeterInputRecord>,
    (layer_index, layer_count, region_count): (usize, usize, usize),
    scale: CoordinateScale,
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
    let offset = first_region_input.map_or(0.0, |input| {
        input.solid_infill_flow.scaled_width(scale) as f32
    });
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
            upper.fill_surfaces =
                rewrite_surfaces(std::mem::take(&mut upper.fill_surfaces), &union, cache)?;
        }
    }
    Ok(())
}

fn rewrite_surfaces(
    surfaces: Vec<RegionSurface>,
    bridge_union: &[ExPolygon],
    cache: &Cache,
) -> Result<Vec<RegionSurface>, SliceError> {
    let (mut keep_surfaces, internals): (Vec<_>, Vec<_>) = surfaces.into_iter().partition(|s| {
        !matches!(
            s.as_parts().0,
            RegionSurfaceKind::Internal | RegionSurfaceKind::InternalSolid
        )
    });
    let mut next_new_surfaces = Vec::new();
    for surface in internals {
        let expolygon = surface.as_parts().1;
        let overlap =
            intersection_ex_with_safety_offset(std::slice::from_ref(expolygon), bridge_union)
                .and_then(|overlap| shrink_then_expand(&overlap, cache.offset))
                .map_err(geometry_error)?;
        if overlap.is_empty() {
            keep_surfaces.push(surface);
            continue;
        }
        next_new_surfaces.extend(overlap.into_iter().map(|expolygon| {
            let mut bridge = surface.clone_with_expolygon(expolygon);
            bridge.retag(RegionSurfaceKind::InternalBridge);
            bridge.set_bridge_angle(cache.angle + std::f64::consts::FRAC_PI_2);
            bridge
        }));
        let leftover =
            difference_ex_with_safety_offset(std::slice::from_ref(expolygon), bridge_union)
                .and_then(|leftover| shrink_then_expand(&leftover, cache.offset))
                .map_err(geometry_error)?;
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
