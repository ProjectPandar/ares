//! `Layer::anchor_bridges_in_neighbours` (`Layer.cpp:213-246` in v2.5.5).

use crate::{
    CancelToken, SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, Polygon, closing_ex, difference_ex,
        difference_polygons_paths, intersection_ex, intersection_ex_polygons,
        intersection_polygons_paths, offset_expolygons_paths, opening_ex, union_expolygons,
    },
    parallel::par_for_each_mut_try,
    project_slice::{
        compensation::PostCompensationPrintObject,
        perimeters::types::PreparedObjectFlows,
        region_slices::{RegionLayer, RegionSurface},
    },
};

const MITER_LIMIT: f64 = 3.0;

pub(in crate::project_slice) fn apply(
    object: &mut PostCompensationPrintObject,
    flows: &PreparedObjectFlows,
    scale: CoordinateScale,
) -> Result<(), SliceError> {
    let (post, lslices) = object.polyhole_parts_mut();
    let layer_count = post.plan.layers.len();
    let region_count = post.regions.len();
    if region_count < 2 || layer_count < 3 {
        return Ok(());
    }
    let mut region_layers: Vec<Vec<RegionLayer>> = post
        .regions
        .iter_mut()
        .map(|region| std::mem::take(&mut region.layers))
        .collect();
    let mut layer_major: Vec<Vec<RegionLayer>> = (0..layer_count)
        .map(|_| {
            (0..region_count)
                .map(|_| RegionLayer {
                    surfaces: Vec::new(),
                })
                .collect()
        })
        .collect();
    for (region_index, layers) in region_layers.iter_mut().enumerate() {
        for (layer_index, layer) in layers.iter_mut().enumerate() {
            layer_major[layer_index][region_index] = std::mem::replace(
                layer,
                RegionLayer {
                    surfaces: Vec::new(),
                },
            );
        }
    }
    let lslices_ref: &[Vec<ExPolygon>] = lslices;
    let cancel = CancelToken::new();
    par_for_each_mut_try(&mut layer_major, &cancel, |layer_index, regions| {
        if layer_index == 0 || layer_index + 1 >= layer_count {
            return Ok(());
        }
        let context = LayerContext {
            lower_lslices: &lslices_ref[layer_index - 1],
            lslices: &lslices_ref[layer_index],
            upper_lslices: &lslices_ref[layer_index + 1],
            layer_index,
            layer_count,
            flows,
            scale,
        };
        anchor_layer(regions, &context).map_err(geometry_error)
    })?;
    for (region_index, layers) in region_layers.iter_mut().enumerate() {
        for (layer_index, layer) in layer_major.iter_mut().enumerate() {
            layers[layer_index] = std::mem::replace(
                &mut layer[region_index],
                RegionLayer {
                    surfaces: Vec::new(),
                },
            );
        }
    }
    for (region, layers) in post.regions.iter_mut().zip(region_layers) {
        region.layers = layers;
    }
    Ok(())
}

struct LayerContext<'a> {
    lower_lslices: &'a [ExPolygon],
    lslices: &'a [ExPolygon],
    upper_lslices: &'a [ExPolygon],
    layer_index: usize,
    layer_count: usize,
    flows: &'a PreparedObjectFlows,
    scale: CoordinateScale,
}

fn anchor_layer(
    regions: &mut [RegionLayer],
    context: &LayerContext<'_>,
) -> Result<(), ClipperError> {
    let LayerContext {
        lower_lslices,
        lslices,
        upper_lslices,
        layer_index,
        layer_count,
        flows,
        scale,
    } = *context;
    for bridge in 0..regions.len() {
        let record = bridge * layer_count + layer_index;
        let Some(bridge_flow) = flows.layers[record] else {
            continue;
        };
        let width_scaled = bridge_flow.ext_perimeter_flow.scaled_width(scale);
        let width = width_scaled as f32;
        let slices = expolygons(&regions[bridge]);
        let overhangs = if slices.is_empty() {
            Vec::new()
        } else {
            opening_ex(
                &difference_ex(&slices, lower_lslices)?,
                width_scaled as f32,
                JoinType::Miter,
                MITER_LIMIT,
            )?
        };
        if overhangs.is_empty() {
            continue;
        }
        let top = opening_ex(
            &difference_ex(lslices, upper_lslices)?,
            width / 2.0,
            JoinType::Miter,
            MITER_LIMIT,
        )?;
        let mut anchors = Vec::new();
        for (neighbour, region) in regions.iter().enumerate() {
            if neighbour == bridge {
                continue;
            }
            let neighbour_record = neighbour * layer_count + layer_index;
            let Some(neighbour_flow) = flows.layers[neighbour_record] else {
                continue;
            };
            let neighbour_slices = expolygons(region);
            if neighbour_slices.is_empty() {
                continue;
            }
            let neighbour_width = neighbour_flow.ext_perimeter_flow.scaled_width(scale) as f32;
            let offset_overhangs =
                offset_expolygons_paths(&overhangs, neighbour_width, JoinType::Miter, MITER_LIMIT)?;
            let offset_lslices =
                offset_expolygons_paths(lslices, -neighbour_width, JoinType::Miter, MITER_LIMIT)?;
            let mut reach = intersection_polygons_paths(&offset_overhangs, &offset_lslices)?;
            if !top.is_empty() {
                reach = difference_polygons_paths(&reach, &flatten_expolygons(&top))?;
            }
            let supported = intersection_ex(&neighbour_slices, lower_lslices)?;
            anchors.extend(intersection_ex_polygons(&supported, &reach)?);
        }
        if anchors.is_empty() {
            continue;
        }
        let inside = offset_expolygons_paths(lslices, -width, JoinType::Miter, MITER_LIMIT)?;
        let anchored = union_expolygons(&slices, &anchors)?;
        let closed = closing_ex(&anchored, width / 2.0, JoinType::Miter, MITER_LIMIT)?;
        let ring = difference_ex(&closed, &anchored)?;
        let offset_anchors =
            offset_expolygons_paths(&anchors, width, JoinType::Miter, MITER_LIMIT)?;
        let reach = intersection_polygons_paths(&offset_anchors, &inside)?;
        let mut gaps = intersection_ex_polygons(&ring, &reach)?;
        if !top.is_empty() {
            gaps = uncovered_gaps(gaps, &top)?;
        }
        anchors.extend(gaps);
        for (neighbour, region) in regions.iter_mut().enumerate() {
            if neighbour == bridge {
                continue;
            }
            let surfaces = expolygons(region);
            if surfaces.is_empty() {
                continue;
            }
            let remaining = difference_ex(&surfaces, &anchors)?;
            set_internal(region, remaining);
        }
        let anchored = union_expolygons(&slices, &anchors)?;
        set_internal(&mut regions[bridge], anchored);
    }
    Ok(())
}

fn uncovered_gaps(gaps: Vec<ExPolygon>, top: &[ExPolygon]) -> Result<Vec<ExPolygon>, ClipperError> {
    let mut kept = Vec::with_capacity(gaps.len());
    for gap in gaps {
        if intersection_ex(std::slice::from_ref(&gap), top)?.is_empty() {
            kept.push(gap);
        }
    }
    Ok(kept)
}

fn expolygons(layer: &RegionLayer) -> Vec<ExPolygon> {
    layer
        .surfaces
        .iter()
        .map(|surface| surface.as_parts().1.clone())
        .collect()
}

fn flatten_expolygons(expolygons: &[ExPolygon]) -> Vec<Polygon> {
    let mut polygons = Vec::new();
    for expolygon in expolygons {
        polygons.push(expolygon.contour().clone());
        polygons.extend(expolygon.holes().iter().cloned());
    }
    polygons
}

fn set_internal(layer: &mut RegionLayer, polygons: Vec<ExPolygon>) {
    layer.surfaces = polygons.into_iter().map(RegionSurface::internal).collect();
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("bridge neighbour anchor geometry: {error:?}"))
}
