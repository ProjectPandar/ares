use std::mem;

use crate::{
    CancelToken, SliceError,
    geometry::{CoordinateScale, ExPolygon, FillRule, union_ex, union_safety_offset_ex},
};

use super::{
    super::{
        elephant_foot::compensate_expolygons,
        region_slices::{PostRegion, PostRegionPrintObject, RegionSurface},
        slice_ordering::order_expolygons,
    },
    PreparedObjectCompensation, geometry_error,
    preflight::PreparedLayerCompensation,
    xy,
};

pub(super) fn build_lslices(
    object: &PostRegionPrintObject,
    backups: Vec<Vec<ExPolygon>>,
    cancel: &CancelToken,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let layer_count = object.plan.layers.len();
    if layer_count == 0 {
        return Ok(Vec::new());
    }
    let backup_len = backups.len();
    let mut lslices = Vec::with_capacity(layer_count);
    for raw in backups {
        lslices.push(order_expolygons(raw));
    }
    let rest_len = layer_count - backup_len;
    if rest_len == 0 {
        return Ok(lslices);
    }
    let rest = match object.regions.as_slice() {
        [] => vec![Vec::new(); rest_len],
        [region] => crate::parallel::par_range_map_ordered_try(rest_len, cancel, |offset| {
            let layer = &region.layers[backup_len + offset];
            Ok(order_expolygons(
                layer
                    .surfaces
                    .iter()
                    .map(|surface| surface.as_parts().1.clone())
                    .collect(),
            ))
        })?,
        regions => crate::parallel::par_range_map_ordered_try(rest_len, cancel, |offset| {
            let layer_index = backup_len + offset;
            let paths = regions
                .iter()
                .flat_map(|region| &region.layers[layer_index].surfaces)
                .flat_map(|surface| {
                    let polygon = surface.as_parts().1;
                    std::iter::once(polygon.contour()).chain(polygon.holes())
                })
                .cloned()
                .collect::<Vec<_>>();
            union_safety_offset_ex(&paths)
                .map(order_expolygons)
                .map_err(|_| geometry_error())
        })?,
    };
    lslices.extend(rest);
    Ok(lslices)
}

pub(super) fn apply_single_region_compensation(
    regions: &mut [PostRegion],
    prepared: PreparedObjectCompensation,
    scale: CoordinateScale,
    cancel: &CancelToken,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let PreparedObjectCompensation {
        backup_len,
        xy_contour,
        xy_hole,
        layers,
        closing_radius_mm: _,
    } = prepared;
    let mut backups = vec![Vec::new(); backup_len];
    let [region] = regions else {
        return Ok(backups);
    };
    if xy_contour == 0.0 && xy_hole == 0.0 && layers.iter().all(Option::is_none) {
        return Ok(backups);
    }
    let inputs: Vec<_> = layers
        .into_iter()
        .enumerate()
        .map(|(layer_index, prepared_layer)| {
            let active = xy_contour != 0.0 || xy_hole != 0.0 || prepared_layer.is_some();
            let surfaces = if active {
                mem::take(&mut region.layers[layer_index].surfaces)
            } else {
                Vec::new()
            };
            (active, prepared_layer, surfaces)
        })
        .collect();
    let results =
        crate::parallel::par_map_try(inputs, cancel, |(active, prepared_layer, surfaces)| {
            if !active {
                return Ok(None);
            }
            let raw = surfaces
                .into_iter()
                .map(|surface| surface.into_parts().1)
                .collect::<Vec<_>>();
            let adjusted = xy::apply(&raw, xy_contour, xy_hole).map_err(|_| geometry_error())?;
            let (compensated, backup) = if let Some(prepared_layer) = prepared_layer {
                let backup = adjusted.clone();
                (
                    apply_elephant_foot(&adjusted, prepared_layer, scale)?,
                    Some(backup),
                )
            } else {
                (adjusted, None)
            };
            let surfaces = compensated
                .into_iter()
                .map(RegionSurface::internal)
                .collect::<Vec<_>>();
            Ok(Some((surfaces, backup)))
        })?;
    for (layer_index, result) in results.into_iter().enumerate() {
        let Some((surfaces, backup)) = result else {
            continue;
        };
        region.layers[layer_index].surfaces = surfaces;
        if let Some(backup) = backup {
            backups[layer_index] = backup;
        }
    }
    Ok(backups)
}

fn apply_elephant_foot(
    source: &[ExPolygon],
    prepared: PreparedLayerCompensation,
    scale: CoordinateScale,
) -> Result<Vec<ExPolygon>, SliceError> {
    let compensated = compensate_expolygons(
        source,
        prepared.minimum_width_mm,
        prepared.compensation_mm,
        scale,
    )
    .map_err(|_| geometry_error())?;
    let paths = compensated
        .into_iter()
        .flat_map(|expolygon| {
            let (contour, holes) = expolygon.into_parts();
            std::iter::once(contour).chain(holes)
        })
        .collect::<Vec<_>>();
    union_ex(&paths, FillRule::NonZero).map_err(|_| geometry_error())
}
