use std::borrow::Cow;

use crate::{
    ProcessBrimType, ProjectVolumeType, SliceError,
    geometry::{self, CoordinateScale},
    project_slice::{
        compensation::{RawBrimVolume, RawFirstLayerGroup},
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::{brim_geometry_error, scaled_f64};
mod intersection;
use intersection::{positive_volume, volumes_intersect};

pub(in crate::project_slice) type FirstLayerGroup = (u64, Vec<usize>, Vec<geometry::ExPolygon>);

pub(in crate::project_slice) fn first_layer_groups(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> Result<Vec<FirstLayerGroup>, SliceError> {
    let object = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let (compensated, _) = object.as_parts();
    if let Some(groups) = compensated.loaded_first_layer_groups() {
        return Ok(groups
            .iter()
            .map(|group| {
                (
                    group.group_id,
                    group.volume_ids.clone(),
                    group.slices.clone(),
                )
            })
            .collect());
    }
    let (_, slices) = compensated.as_parts();
    let first = slices.first().map_or(&[][..], Vec::as_slice);
    let resolution = traversal.resolved.views.full.process.print.resolution.0;
    let groups = first_layer_groups_for_volumes(
        compensated.volume_slices(),
        first,
        resolution,
        traversal.scale,
    )?;
    Ok(groups
        .into_iter()
        .map(|group| (group.group_id, group.volume_ids, group.slices))
        .collect())
}

pub(in crate::project_slice) fn first_layer_groups_for_volumes(
    volume_slices: &[RawBrimVolume],
    layer_slices: &[geometry::ExPolygon],
    resolution_mm: f64,
    scale: CoordinateScale,
) -> Result<Vec<RawFirstLayerGroup>, SliceError> {
    let resolution = scaled_f64(scale, resolution_mm)?;
    let offset = scaled_f64(scale, 0.05)?;
    Ok(
        group_volume_slices(volume_slices, layer_slices, resolution, offset)?
            .into_iter()
            .map(|group| RawFirstLayerGroup {
                group_id: group.group_id,
                volume_ids: group.volume_ids,
                slices: group.slices,
            })
            .collect(),
    )
}

pub(super) struct BrimVolumeGroup {
    pub(super) group_id: u64,
    pub(super) volume_ids: Vec<usize>,
    pub(super) slices: Vec<geometry::ExPolygon>,
}

impl BrimVolumeGroup {
    pub(super) fn brim_slices(
        &self,
        efc_bottom: Option<&[geometry::ExPolygon]>,
    ) -> Result<Cow<'_, [geometry::ExPolygon]>, SliceError> {
        // Brim.cpp:553-559 clips the per-polygon consumer, not group width estimation.
        match efc_bottom {
            Some(bottom) => geometry::intersection_ex(bottom, &self.slices)
                .map(Cow::Owned)
                .map_err(brim_geometry_error),
            None => Ok(Cow::Borrowed(&self.slices)),
        }
    }
}

/// `Brim.cpp:609-615`: both owners lack an inner brim, but only `NoBrim` lacks outer mode.
pub(super) fn non_emitting_mask(
    groups: &[BrimVolumeGroup],
    efc_bottom: Option<&[geometry::ExPolygon]>,
    mode: ProcessBrimType,
    spacing: f32,
) -> Result<Vec<geometry::ExPolygon>, SliceError> {
    use crate::brims::inner::{no_inner_hole_strip, no_outer_contour_mask, reversed_holes};
    let mut mask = Vec::new();
    for group in groups {
        for polygon in group.brim_slices(efc_bottom)?.iter() {
            let holes = reversed_holes(polygon);
            mask.extend(no_inner_hole_strip(&holes, spacing)?);
            if mode == ProcessBrimType::NoBrim {
                mask.extend(no_outer_contour_mask(polygon, &holes, spacing)?);
            }
        }
    }
    Ok(mask)
}

pub(super) fn volume_materials(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    filament_types: &[String],
) -> Vec<(usize, String)> {
    let (source_index, _) = traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity();
    let object = &traversal.project.objects()[source_index];
    let object_extruder = object
        .region_overrides()
        .extruder
        .map_or(1, |value| value.0);
    object
        .volumes()
        .iter()
        .enumerate()
        .filter_map(|(index, volume)| {
            let extruder = volume
                .region_overrides()
                .extruder
                .map_or(object_extruder, |value| value.0);
            (extruder > 0).then(|| {
                (
                    index,
                    filament_types
                        .get(extruder as usize - 1)
                        .cloned()
                        .unwrap_or_default(),
                )
            })
        })
        .collect()
}

pub(super) fn object_adhesion(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    first_layer_regions: &[crate::project_slice::extrusion_islands::RegionToolUsage],
    volume_materials: &[(usize, String)],
) -> f64 {
    let input = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let regions = input.as_parts().0.as_parts().0.as_parts().2;
    // Brim.cpp:120-148: has_extrusions gates the region, but its external
    // perimeter extruder is selected even when only fill entities exist.
    let extruders = first_layer_regions
        .iter()
        .zip(regions)
        .filter(|(usage, _)| {
            usage.perimeters || usage.internal_solid || usage.top || usage.bottom || usage.infill
        })
        .map(|(_, region)| region.options.outer_wall_filament_id.0);
    let object = &traversal.project.objects()[input.identity().0];
    let object_extruder = object
        .region_overrides()
        .extruder
        .map_or(1, |value| value.0);
    // volume_materials retains model order. Last matching volume wins;
    // unused configured filaments and non-extruding regions do not vote.
    volume_materials
        .iter()
        .rfind(|(index, _)| {
            let extruder = object.volumes()[*index]
                .region_overrides()
                .extruder
                .map_or(object_extruder, |value| value.0);
            extruders.clone().any(|used| used == extruder)
        })
        .map_or(1.0, |(_, name)| {
            super::auto::material_terms(std::iter::once(name.as_str())).0
        })
}

pub(super) fn group_volume_slices(
    slices: &[RawBrimVolume],
    layer_slices: &[geometry::ExPolygon],
    resolution: f64,
    offset_value: f64,
) -> Result<Vec<BrimVolumeGroup>, SliceError> {
    use geometry::{JoinType, offset_expolygons};
    // PrintObjectSlice.cpp:557-609: simplify every volume slice, then use
    // the fixed +0.05mm safety offset for doesVolumeIntersect on every layer.
    let offset = offset_value;
    let model_parts = slices
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        .count();
    let mut positive = Vec::new();
    let mut negative = Vec::new();
    for volume in slices {
        if volume.volume_type == ProjectVolumeType::NegativeVolume {
            let mut raw = volume.layers.first().cloned().unwrap_or_default();
            for expolygon in &mut raw {
                expolygon.douglas_peucker(resolution);
            }
            negative.push(raw);
        } else if volume.volume_type == ProjectVolumeType::ModelPart {
            positive.push(positive_volume(
                volume.source_volume_index,
                &volume.layers,
                resolution,
                offset as f32,
                model_parts > 1,
            )?);
        }
    }
    // PrintObjectSlice.cpp:580-663 groupingVolumes: union-find over volume
    // indices, retaining the first volume as the group representative.
    let mut parent: Vec<usize> = (0..positive.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (i, left) in positive.iter().enumerate() {
        for (j, right) in positive.iter().enumerate().skip(i + 1) {
            if !volumes_intersect(left, right)? {
                continue;
            }
            let ri = root(&mut parent, i);
            let rj = root(&mut parent, j);
            if ri == rj {
                continue;
            }
            parent[rj] = ri;
        }
    }
    let mut groups = Vec::<BrimVolumeGroup>::new();
    let mut group_index = std::collections::BTreeMap::<usize, usize>::new();
    for (i, positive_volume) in positive.iter().enumerate() {
        let r = root(&mut parent, i);
        let index = if let Some(&index) = group_index.get(&r) {
            index
        } else {
            let index = groups.len();
            groups.push(BrimVolumeGroup {
                group_id: r as u64,
                volume_ids: Vec::new(),
                slices: Vec::new(),
            });
            group_index.insert(r, index);
            index
        };
        groups[index]
            .volume_ids
            .push(positive_volume.source_volume_index);
        groups[index]
            .slices
            .extend(positive_volume.first_layer.clone());
    }
    // :517-596 unions the group's expanded polygons and contracts by the
    // offset before the final Douglas-Peucker pass.
    for group in &mut groups {
        let mut expanded = offset_expolygons(&group.slices, offset as f32, JoinType::Miter, 3.0)
            .map_err(brim_geometry_error)?;
        expanded = geometry::union_expolygons(&expanded, &[]).map_err(brim_geometry_error)?;
        group.slices = offset_expolygons(&expanded, -(offset as f32), JoinType::Miter, 3.0)
            .map_err(brim_geometry_error)?;
        for expolygon in &mut group.slices {
            expolygon.douglas_peucker(resolution);
        }
    }
    // PrintObjectSlice.cpp:608-626 applyNegtiveVolumes: append negative
    // first-layer slices, difference them from each group, then simplify.
    let mut neg_total = Vec::new();
    for raw in negative {
        neg_total.extend(raw);
    }
    if !neg_total.is_empty() {
        for group in &mut groups {
            group.slices =
                geometry::difference_ex(&group.slices, &neg_total).map_err(brim_geometry_error)?;
            for expolygon in &mut group.slices {
                expolygon.douglas_peucker(resolution);
            }
        }
    }
    // PrintObjectSlice.cpp:628-660 reGroupingLayerPolygons: the actual
    // first-layer lslices are assigned to the group with the smallest
    // difference area, then replace the temporary union with those lslices.
    // Keep this assignment separate from the union used only for overlap
    // testing, matching the upstream groupVector order.
    let mut assigned = groups
        .iter()
        .map(|group| BrimVolumeGroup {
            group_id: group.group_id,
            volume_ids: group.volume_ids.clone(),
            slices: Vec::new(),
        })
        .collect::<Vec<_>>();
    let comparison_slices = groups
        .iter()
        .map(|group| {
            let mut slices = group.slices.clone();
            for polygon in &mut slices {
                polygon.douglas_peucker(resolution);
            }
            slices
        })
        .collect::<Vec<_>>();
    for expolygon in layer_slices.iter().cloned() {
        assign_polygon(expolygon, &comparison_slices, &mut assigned, resolution)?;
    }
    Ok(assigned)
}

fn assign_polygon(
    expolygon: geometry::ExPolygon,
    comparison_slices: &[Vec<geometry::ExPolygon>],
    assigned: &mut [BrimVolumeGroup],
    resolution: f64,
) -> Result<(), SliceError> {
    let mut simplified = expolygon.clone();
    simplified.douglas_peucker(resolution);
    let mut min_area = simplified.area();
    if min_area <= 0.0 {
        return Ok(());
    }
    let mut best = None;
    for (index, group_slices) in comparison_slices.iter().enumerate() {
        let diff = geometry::difference_ex(std::slice::from_ref(&simplified), group_slices)
            .map_err(brim_geometry_error)?;
        let area = diff.iter().map(geometry::ExPolygon::area).sum::<f64>();
        if area < min_area {
            min_area = area;
            best = Some(index);
        }
    }
    let Some(index) = best else {
        return Ok(());
    };
    assigned[index].slices.push(expolygon);
    Ok(())
}

pub(super) fn model_mesh_bbox(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    volume_ids: Option<&[usize]>,
) -> [f64; 3] {
    let (source_index, transform_index) = traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity();
    let object = &traversal.project.objects()[source_index];
    let instance = object.instances()[transform_index].transform();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for (source_index, volume) in object.volumes().iter().enumerate() {
        if volume.volume_type() != ProjectVolumeType::ModelPart {
            continue;
        }
        if let Some(ids) = volume_ids
            && !ids.contains(&source_index)
        {
            continue;
        }
        let transform = instance.then(volume.transform());
        for &vertex in volume.mesh().vertices() {
            let point = transform.transform_point(vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
    }
    [max[0] - min[0], max[1] - min[1], max[2] - min[2]]
}
