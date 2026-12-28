//! PrintObjectSlice.cpp1033–1141: split actual LayerRegion slices by fuzzy masks.
use super::{ByRegion, ObjectRegions, bounds, clip_error, paths, range_lookup};
use crate::{
    SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, FillRule, JoinType, closing_ex,
        difference_polygons_paths, intersection_ex, opening_paths, union_ex,
    },
    project::region_graph::FuzzyRegion,
    project_slice::region_slices::{PostRegionPrintObject, RegionSurface},
};

fn split_layer(
    object: &mut PostRegionPrintObject,
    layer: usize,
    regions: &[FuzzyRegion],
    mask: &[ExPolygon],
    scale: CoordinateScale,
) -> Result<bool, ClipperError> {
    let Some(mask_box) = bounds(mask) else {
        return Ok(false);
    };
    let mut output = vec![ByRegion::default(); object.regions.len()];
    let mut any_moved = false;
    let mut first = 0;
    for parent in &mut object.regions {
        if first == regions.len() || parent.layers[layer].surfaces.is_empty() {
            continue;
        }
        let Some(index) = regions[first..]
            .iter()
            .position(|region| region.parent_region_id == parent.id)
        else {
            continue;
        };
        first += index;
        let target = &regions[first];
        first += 1;
        let original = std::mem::take(&mut parent.layers[layer].surfaces)
            .into_iter()
            .map(|surface| surface.into_parts().1)
            .collect::<Vec<_>>();
        let parent_box = bounds(&original).unwrap();
        let mut remaining = paths(original.iter().cloned());
        if parent_box.overlap(mask_box) && target.region_id != parent.id {
            let stolen = intersection_ex(&original, mask)?;
            if !stolen.is_empty() {
                any_moved = true;
                output[target.region_id].append(stolen);
            }
            remaining = difference_polygons_paths(&remaining, &paths(mask.iter().cloned()))?;
            if !remaining.is_empty() {
                let delta = scale.scaled_delta(5.0 * 1e-4) as f32;
                remaining = opening_paths(
                    &paths(union_ex(&remaining, FillRule::NonZero)?),
                    delta,
                    delta,
                    JoinType::Miter,
                    3.0,
                )?;
            }
        }
        if !remaining.is_empty() {
            output[parent.id].append(union_ex(&remaining, FillRule::NonZero)?);
        }
    }
    for (region, mut data) in object.regions.iter_mut().zip(output) {
        if data.needs_merge {
            data.polygons = closing_ex(
                &data.polygons,
                scale.scaled_delta(10.0 * 1e-4) as f32,
                JoinType::Miter,
                3.0,
            )?;
        }
        region.layers[layer].surfaces = data
            .polygons
            .into_iter()
            .map(RegionSurface::internal)
            .collect();
    }
    Ok(any_moved)
}

pub(in crate::project_slice::region_slices::painted) fn apply(
    object: &mut PostRegionPrintObject,
    metadata: &ObjectRegions,
    segmentation: Vec<Vec<Vec<ExPolygon>>>,
    scale: CoordinateScale,
) -> Result<bool, SliceError> {
    let mut range = range_lookup::first(&metadata.ranges, object.plan.layers[0].slice_z);
    let mut any_moved = false;
    for (layer, masks) in segmentation.into_iter().enumerate() {
        range = range_lookup::next(&metadata.ranges, range, object.plan.layers[layer].slice_z);
        debug_assert_eq!(masks.len(), 1);
        any_moved |= split_layer(object, layer, &metadata.fuzzy[range], &masks[0], scale)
            .map_err(clip_error)?;
    }
    Ok(any_moved)
}
