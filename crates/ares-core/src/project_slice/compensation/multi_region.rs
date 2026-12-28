use crate::{
    CancelToken, SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, FillRule, JoinType, Polygon,
        difference_ex_polygons, intersection_ex, offset_expolygon_refs_paths, offset_expolygons,
        union_ex,
    },
};

use super::{
    super::{
        elephant_foot::compensate_expolygons,
        region_slices::{PostRegion, RegionSurface},
    },
    PreparedObjectCompensation, geometry_error, xy,
};

// PrintObjectSlice.cpp:1503-1556: compensate the merged outline, then split it.
pub(super) fn apply(
    regions: &mut [PostRegion],
    prepared: &PreparedObjectCompensation,
    scale: CoordinateScale,
    cancel: &CancelToken,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    let max_growth = prepared.xy_contour.max(prepared.xy_hole);
    let min_growth = prepared.xy_contour.min(prepared.xy_hole);
    let scaled_epsilon = scale.scaled_delta(0.0001) as f32;
    // PrintObjectSlice.cpp:1535 computes `eps` per PrintObject from its own `slice_closing_radius`.
    let eps = (scale.scaled_delta(prepared.closing_radius_mm) * 1.5) as f32;
    let active_regions: Vec<bool> = regions
        .iter()
        .map(|region| {
            let options = &region.options;
            options.bottom_shell_layers.0 > 0
                || options.top_shell_layers.0 > 0
                || options.sparse_infill_density.0 > 0.0
                || options.wall_loops.0 > 0
        })
        .collect();
    let layer_results =
        crate::parallel::par_range_map_ordered_try(prepared.layers.len(), cancel, |layer_index| {
            let compensation = prepared.layers[layer_index];
            if !(max_growth > 0.0 || min_growth < 0.0 || compensation.is_some()) {
                return Ok(None);
            }
            let mut region_slices: Vec<Vec<ExPolygon>> =
                regions.iter().map(|r| slices(r, layer_index)).collect();
            if max_growth > 0.0 {
                grow_regions(
                    &mut region_slices,
                    &active_regions,
                    prepared,
                    scaled_epsilon,
                )?;
            }
            let mut backup = None;
            if min_growth < 0.0 || compensation.is_some() {
                let mut trimming = if let Some(compensation) = compensation {
                    let outline = merged(&region_slices, &active_regions, eps)
                        .and_then(|outline| offset_expolygons(&outline, -eps, JoinType::Miter, 3.0))
                        .map_err(|_| geometry_error())?;
                    backup = Some(outline.clone());
                    compensate_expolygons(
                        &outline,
                        compensation.minimum_width_mm,
                        compensation.compensation_mm,
                        scale,
                    )
                    .map_err(|_| geometry_error())?
                } else {
                    merged(&region_slices, &active_regions, scaled_epsilon)
                        .map_err(|_| geometry_error())?
                };
                if min_growth < 0.0 {
                    trimming = xy::apply(
                        &trimming,
                        prepared.xy_contour.min(0.0),
                        prepared.xy_hole.min(0.0),
                    )
                    .map_err(|_| geometry_error())?;
                }
                for current in &mut region_slices {
                    *current = intersection_ex(current, &trimming).map_err(|_| geometry_error())?;
                }
            }
            Ok(Some((region_slices, backup)))
        })?;
    let mut backups = vec![Vec::new(); prepared.backup_len];
    for (layer_index, result) in layer_results.into_iter().enumerate() {
        let Some((region_slices, backup)) = result else {
            continue;
        };
        if let Some(backup) = backup {
            backups[layer_index] = backup;
        }
        for (region, slices) in regions.iter_mut().zip(region_slices) {
            set_slices(region, layer_index, slices);
        }
    }
    Ok(backups)
}

fn grow_regions(
    region_slices: &mut [Vec<ExPolygon>],
    active_regions: &[bool],
    prepared: &PreparedObjectCompensation,
    scaled_epsilon: f32,
) -> Result<(), SliceError> {
    let outline = merged(region_slices, active_regions, scaled_epsilon)
        .and_then(|outline| union_ex(&paths(&outline), FillRule::NonZero))
        .and_then(|outline| {
            xy::apply(
                &outline,
                prepared.xy_contour.max(0.0),
                prepared.xy_hole.max(0.0),
            )
        })
        .map_err(|_| geometry_error())?;
    let max_growth = prepared.xy_contour.max(prepared.xy_hole);
    let mut processed = Vec::new();
    let region_count = region_slices.len();
    for (region_index, current) in region_slices.iter_mut().enumerate() {
        let mut next = offset_expolygons(current, max_growth, JoinType::Miter, 3.0)
            .and_then(|grown| intersection_ex(&grown, &outline))
            .map_err(|_| geometry_error())?;
        if region_index > 0 {
            next = difference_ex_polygons(&next, &processed).map_err(|_| geometry_error())?;
        }
        if region_index + 1 < region_count {
            processed.extend(paths(&next));
        }
        *current = next;
    }
    Ok(())
}

fn slices(region: &PostRegion, layer_index: usize) -> Vec<ExPolygon> {
    region.layers[layer_index]
        .surfaces
        .iter()
        .map(|surface| surface.as_parts().1.clone())
        .collect()
}

fn set_slices(region: &mut PostRegion, layer_index: usize, slices: Vec<ExPolygon>) {
    region.layers[layer_index].surfaces = slices.into_iter().map(RegionSurface::internal).collect();
}

fn paths(slices: &[ExPolygon]) -> Vec<Polygon> {
    slices
        .iter()
        .flat_map(|polygon| std::iter::once(polygon.contour()).chain(polygon.holes()))
        .cloned()
        .collect()
}

// Layer.cpp:119-138::merged excludes subtractor regions with no extrusion.
fn merged(
    region_slices: &[Vec<ExPolygon>],
    active_regions: &[bool],
    offset: f32,
) -> Result<Vec<ExPolygon>, ClipperError> {
    let delta = if offset == 0.0 { 0.0001_f32 } else { offset };
    let mut polygons = Vec::new();
    for (slices, &active) in region_slices.iter().zip(active_regions) {
        if active {
            let refs = slices.iter().collect::<Vec<_>>();
            polygons.extend(offset_expolygon_refs_paths(
                &refs,
                delta,
                JoinType::Miter,
                3.0,
            )?);
        }
    }
    let outline = union_ex(&polygons, FillRule::NonZero)?;
    if offset == 0.0 {
        offset_expolygons(&outline, -0.0001_f32, JoinType::Miter, 3.0)
    } else {
        Ok(outline)
    }
}
