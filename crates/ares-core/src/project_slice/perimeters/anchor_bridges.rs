//! `Layer::anchor_bridges_in_neighbours` (`Layer.cpp:213-246` in v2.5.5).

use crate::{
    SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, closing_ex, difference_ex,
        intersection_ex, offset_expolygons, opening_ex, union_expolygons,
    },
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
    if post.regions.len() < 2 || layer_count < 3 {
        return Ok(());
    }
    for layer_index in 1..layer_count - 1 {
        let context = LayerContext {
            lower_lslices: &lslices[layer_index - 1],
            lslices: &lslices[layer_index],
            upper_lslices: &lslices[layer_index + 1],
            layer_index,
            layer_count,
            flows,
            scale,
        };
        anchor_layer(&mut post.regions, &context).map_err(geometry_error)?;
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
    regions: &mut [crate::project_slice::region_slices::PostRegion],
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
        let width = bridge_flow.ext_perimeter_flow.scaled_width(scale) as f32;
        let slices = expolygons(&regions[bridge].layers[layer_index]);
        let overhangs = if slices.is_empty() || lower_lslices.is_empty() {
            Vec::new()
        } else {
            opening_ex(
                &difference_ex(&slices, lower_lslices)?,
                width,
                JoinType::Miter,
                MITER_LIMIT,
            )?
        };
        if overhangs.is_empty() {
            continue;
        }
        let top = if lslices.is_empty() || upper_lslices.is_empty() {
            Vec::new()
        } else {
            opening_ex(
                &difference_ex(lslices, upper_lslices)?,
                width / 2.0,
                JoinType::Miter,
                MITER_LIMIT,
            )?
        };
        let mut anchors = Vec::new();
        for (neighbour, region) in regions.iter().enumerate() {
            if neighbour == bridge {
                continue;
            }
            let neighbour_record = neighbour * layer_count + layer_index;
            let Some(neighbour_flow) = flows.layers[neighbour_record] else {
                continue;
            };
            let neighbour_slices = expolygons(&region.layers[layer_index]);
            if neighbour_slices.is_empty() {
                continue;
            }
            let neighbour_width = neighbour_flow.ext_perimeter_flow.scaled_width(scale) as f32;
            let mut reach = intersection_ex(
                &offset_expolygons(&overhangs, neighbour_width, JoinType::Miter, MITER_LIMIT)?,
                &offset_expolygons(lslices, -neighbour_width, JoinType::Miter, MITER_LIMIT)?,
            )?;
            if !top.is_empty() {
                reach = difference_ex(&reach, &top)?;
            }
            let supported = intersection_ex(&neighbour_slices, lower_lslices)?;
            anchors.extend(intersection_ex(&supported, &reach)?);
        }
        if anchors.is_empty() {
            continue;
        }
        let inside = offset_expolygons(lslices, -width, JoinType::Miter, MITER_LIMIT)?;
        let anchored = union_expolygons(&slices, &anchors)?;
        let closed = closing_ex(&anchored, width / 2.0, JoinType::Miter, MITER_LIMIT)?;
        let ring = difference_ex(&closed, &anchored)?;
        let reach = intersection_ex(
            &offset_expolygons(&anchors, width, JoinType::Miter, MITER_LIMIT)?,
            &inside,
        )?;
        let mut gaps = intersection_ex(&ring, &reach)?;
        if !top.is_empty() {
            gaps = uncovered_gaps(gaps, &top)?;
        }
        anchors.extend(gaps);
        for (neighbour, region) in regions.iter_mut().enumerate() {
            if neighbour == bridge {
                continue;
            }
            let surfaces = expolygons(&region.layers[layer_index]);
            if surfaces.is_empty() {
                continue;
            }
            let remaining = difference_ex(&surfaces, &anchors)?;
            set_internal(&mut region.layers[layer_index], remaining);
        }
        let anchored = union_expolygons(&slices, &anchors)?;
        set_internal(&mut regions[bridge].layers[layer_index], anchored);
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

fn set_internal(layer: &mut RegionLayer, polygons: Vec<ExPolygon>) {
    layer.surfaces = polygons.into_iter().map(RegionSurface::internal).collect();
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("bridge neighbour anchor geometry: {error:?}"))
}
