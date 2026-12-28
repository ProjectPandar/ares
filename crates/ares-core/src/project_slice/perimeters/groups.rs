use std::collections::BTreeMap;

use super::types::RegionLayerIndex;
use crate::geometry::ExPolygon;
use crate::project_slice::region_slices::{PostRegion, RegionSurface};
use crate::{
    SliceError,
    geometry::{JoinType, SAFETY_OFFSET, offset_expolygons},
};

pub(super) mod clip;
mod compatibility;
pub(super) mod overhangs;
pub(super) mod redistribute;

pub(super) fn is_perimeter_compatible(
    a: &crate::RegionOptions,
    b: &crate::RegionOptions,
    filament_map: &[crate::OrcaInt],
) -> bool {
    compatibility::is_compatible(a, b, filament_map)
}

#[derive(Clone)]
pub(super) struct PerimeterGroup {
    pub(super) owner: RegionLayerIndex,
    pub(super) members: Vec<RegionLayerIndex>,
    pub(super) clipped: Vec<ExPolygon>,
    pub(super) merged_surfaces: Option<Vec<RegionSurface>>,
}

// Layer.cpp::make_perimeters: physical layer, first compatible region, surface bucket.
pub(super) fn prepare(
    regions: &[PostRegion],
    layer_count: usize,
    filament_map: &[crate::OrcaInt],
) -> Result<Vec<PerimeterGroup>, SliceError> {
    let mut groups = Vec::new();
    for layer_index in 0..layer_count {
        prepare_layer(regions, layer_index, &mut groups, filament_map)?;
    }
    Ok(groups)
}

fn prepare_layer(
    regions: &[PostRegion],
    layer_index: usize,
    groups: &mut Vec<PerimeterGroup>,
    filament_map: &[crate::OrcaInt],
) -> Result<(), SliceError> {
    let mut done = vec![false; regions.len()];
    for (region_index, region) in regions.iter().enumerate() {
        if done[region_index] || region.layers[layer_index].surfaces.is_empty() {
            continue;
        }
        done[region_index] = true;
        let first = RegionLayerIndex {
            region_index,
            layer_index,
        };
        let mut members = vec![first];
        let mut owner = first;
        for (other_index, other) in regions.iter().enumerate().skip(region_index + 1) {
            // Layer.cpp:242 keeps independently tagged volumes in separate wall groups.
            if other.layers[layer_index].surfaces.is_empty()
                || region.gradient_volume_id != other.gradient_volume_id
                || !compatibility::is_compatible(&region.options, &other.options, filament_map)
            {
                continue;
            }
            done[other_index] = true;
            let member = RegionLayerIndex {
                region_index: other_index,
                layer_index,
            };
            members.push(member);
            if other.options.sparse_infill_density.0
                > regions[owner.region_index].options.sparse_infill_density.0
            {
                owner = member;
            }
        }
        groups.push(PerimeterGroup {
            owner,
            members,
            clipped: Vec::new(),
            merged_surfaces: None,
        });
    }
    Ok(())
}

pub(super) fn merge(
    regions: &[PostRegion],
    groups: &mut [PerimeterGroup],
) -> Result<(), SliceError> {
    for group in groups {
        if group.members.len() > 1 || !group.clipped.is_empty() {
            group.merged_surfaces = Some(merge_surfaces(regions, &group.members, &group.clipped)?);
        }
    }
    Ok(())
}

fn merge_surfaces(
    regions: &[PostRegion],
    members: &[RegionLayerIndex],
    clipped: &[ExPolygon],
) -> Result<Vec<RegionSurface>, SliceError> {
    let mut buckets = BTreeMap::<u16, Vec<RegionSurface>>::new();
    for member in members {
        for surface in &regions[member.region_index].layers[member.layer_index].surfaces {
            buckets
                .entry(surface.as_parts().5)
                .or_default()
                .push(surface.clone());
        }
    }
    if let Some(first) = buckets.values_mut().next()
        && let Some(template) = first.first().cloned()
    {
        first.extend(
            clipped
                .iter()
                .map(|expolygon| template.clone_with_expolygon(expolygon.clone())),
        );
    }
    let mut merged = Vec::new();
    for sources in buckets.into_values() {
        let polygons = sources
            .iter()
            .map(|surface| surface.as_parts().1.clone())
            .collect::<Vec<_>>();
        let offset =
            offset_expolygons(&polygons, SAFETY_OFFSET, JoinType::Miter, 3.0).map_err(|_| {
                SliceError::InvalidInput("invalid compatible perimeter geometry".into())
            })?;
        merged.extend(
            offset
                .into_iter()
                .map(|polygon| sources[0].clone_with_expolygon(polygon)),
        );
    }
    Ok(merged)
}
