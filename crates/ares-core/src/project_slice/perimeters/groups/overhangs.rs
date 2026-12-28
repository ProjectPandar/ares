//! `neighbours_along_overhangs` (`Layer.cpp:300-327` in v2.5.5).

use super::PerimeterGroup;
use crate::{
    SliceError,
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, Polygon, difference_ex,
        difference_ex_polygons, intersection_ex, offset_expolygons, opening_ex, union_expolygons,
    },
    project_slice::{
        compensation::PostCompensationPrintObject,
        perimeters::types::PreparedObjectFlows,
        region_slices::{PostRegion, RegionSurface},
    },
};

const MITER_LIMIT: f64 = 3.0;
const EXTERNAL_INFILL_MARGIN_MM: f64 = 3.0;

pub(in crate::project_slice::perimeters) fn apply(
    object: &PostCompensationPrintObject,
    flows: &PreparedObjectFlows,
    scale: CoordinateScale,
    groups: &mut [PerimeterGroup],
) -> Result<(), SliceError> {
    let (post, lslices) = object.as_parts();
    let (plan, _, regions) = post.as_parts();
    let layer_count = plan.layers.len();
    for group in groups {
        let Some(first) = group.members.first() else {
            continue;
        };
        let layer_index = first.layer_index;
        let front = first.region_index;
        let Some(front_flow) = flows.layers[front * layer_count + layer_index] else {
            group.clipped.clear();
            continue;
        };
        let wall_loops = regions[front].options.wall_loops.0;
        let mut clipped = if layer_index == 0 || wall_loops <= 0 {
            Vec::new()
        } else {
            neighbours_along_overhangs(regions, lslices, group, front_flow, scale)
                .map_err(geometry_error)?
        };
        let mut group_polygons = Vec::new();
        for member in &group.members {
            let layer = &regions[member.region_index].layers[member.layer_index];
            group_polygons.extend(flatten_surfaces(&layer.surfaces));
        }
        for member in &group.members {
            let layer = &regions[member.region_index].layers[member.layer_index];
            let slices = expolygons(&layer.surfaces);
            let raw = object.raw_slices(member.region_index, member.layer_index);
            if slices.as_slice() != raw {
                clipped
                    .extend(difference_ex_polygons(raw, &group_polygons).map_err(geometry_error)?);
            }
        }
        group.clipped = union_expolygons(&clipped, &[]).map_err(geometry_error)?;
    }
    Ok(())
}

fn neighbours_along_overhangs(
    regions: &[PostRegion],
    lslices: &[Vec<ExPolygon>],
    group: &PerimeterGroup,
    front_flow: crate::project_slice::perimeters::types::PerimeterFlows,
    scale: CoordinateScale,
) -> Result<Vec<ExPolygon>, ClipperError> {
    let layer_index = group.members[0].layer_index;
    let members = &group.members;
    let mut own = Vec::new();
    let mut others = Vec::new();
    for (index, region) in regions.iter().enumerate() {
        let layer = &region.layers[layer_index];
        let is_member = members.iter().any(|member| member.region_index == index);
        let target = if is_member { &mut own } else { &mut others };
        target.extend(expolygons(&layer.surfaces));
    }
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let wall_width = front_flow.ext_perimeter_flow.scaled_width(scale) as f32;
    let lower = &lslices[layer_index - 1];
    let overhangs = opening_ex(
        &difference_ex(&own, lower)?,
        wall_width,
        JoinType::Miter,
        MITER_LIMIT,
    )?;
    if overhangs.is_empty() {
        return Ok(Vec::new());
    }
    let wall_loops = regions[members[0].region_index].options.wall_loops.0;
    let spacing = front_flow.perimeter_flow.scaled_spacing(scale) as f32;
    let walls = wall_width + wall_loops as f32 * spacing;
    let margin = scale.scaled_delta(EXTERNAL_INFILL_MARGIN_MM) as f32;
    let mut out = intersection_ex(
        &others,
        &offset_expolygons(
            &overhangs,
            walls + wall_width + margin,
            JoinType::Miter,
            MITER_LIMIT,
        )?,
    )?;
    let along = offset_expolygons(&overhangs, 2.0 * wall_width, JoinType::Miter, MITER_LIMIT)?;
    let mut kept = Vec::with_capacity(out.len());
    for expolygon in out {
        if !intersection_ex(&along, std::slice::from_ref(&expolygon))?.is_empty() {
            kept.push(expolygon);
        }
    }
    out = kept;
    if !out.is_empty() {
        let offset_out = offset_expolygons(&out, walls, JoinType::Miter, MITER_LIMIT)?;
        let offset_own = offset_expolygons(&own, wall_width / 2.0, JoinType::Miter, MITER_LIMIT)?;
        let union = union_expolygons(&lslices[layer_index], &offset_own)?;
        out.extend(difference_ex(&offset_out, &union)?);
    }
    Ok(out)
}

fn expolygons(surfaces: &[RegionSurface]) -> Vec<ExPolygon> {
    surfaces
        .iter()
        .map(|surface| surface.as_parts().1.clone())
        .collect()
}

fn flatten_surfaces(surfaces: &[RegionSurface]) -> Vec<Polygon> {
    let mut polygons = Vec::new();
    for surface in surfaces {
        let expolygon = surface.as_parts().1;
        polygons.push(expolygon.contour().clone());
        polygons.extend(expolygon.holes().iter().cloned());
    }
    polygons
}

fn geometry_error(error: ClipperError) -> SliceError {
    SliceError::InvalidInput(format!("perimeter overhang clipping geometry: {error:?}"))
}
