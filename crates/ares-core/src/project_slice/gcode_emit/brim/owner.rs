//! Brim.cpp:619-633,1004-1010: instance areas collected as per-instance
//! map entries under one PrintObject ID.
use super::bed_area::translate;
use super::types::{InstanceArea, InstanceBrim};
use super::{BrimPlan, bed_area};
use crate::{
    geometry::{BoundingBox, ExPolygon, Point},
    project_slice::{
        gcode_emit::footprint, perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

/// One `brimAreaMap` entry: `{object_id, instance_idx}` → translated area.
pub(super) struct InstanceEntry {
    pub(super) copy: usize,
    pub(super) area: Vec<ExPolygon>,
}

pub(super) struct Area {
    pub(super) entries: Vec<InstanceEntry>,
    pub(super) flow: crate::project_slice::perimeters::types::Flow,
    pub(super) spacing: f32,
    pub(super) resolution: f64,
    pub(super) logical_filament: usize,
    pub(super) collision_volumes: Option<bed_area::CollisionVolumeSource>,
}

impl Area {
    /// Brim.cpp:980–984 records area extents before brim infill.
    pub(super) fn bounds(&self) -> Option<BoundingBox> {
        BoundingBox::from_points(
            self.entries
                .iter()
                .flat_map(|entry| &entry.area)
                .flat_map(|polygon| polygon.contour().points().iter().copied()),
        )
    }
}

fn claim_order(
    areas: &[Option<Area>],
    traversal: &PreparedPostClassicTraversal,
) -> Vec<(u32, usize, usize, usize)> {
    let mut order = Vec::new();
    for (area_index, area) in areas.iter().enumerate() {
        let Some(area) = area else {
            continue;
        };
        let object_id = source_object(traversal, area_index).id();
        for (entry_index, entry) in area.entries.iter().enumerate() {
            order.push((object_id, entry.copy, area_index, entry_index));
        }
    }
    order
}

pub(super) fn finalize_areas(
    mut areas: Vec<Option<Area>>,
    traversal: &PreparedPostClassicTraversal,
    (no_brim_area, object_islands, tower_exclusions): (&[ExPolygon], &[ExPolygon], &[ExPolygon]),
    combine: bool,
    cancel: &crate::CancelToken,
) -> Result<super::GeneratedBrims, crate::SliceError> {
    // Brim.cpp:687-751,947-958: clipping and retention run for both
    // modes. Only uncombined brims subtract earlier claims.
    {
        let mut clip_tasks = Vec::new();
        for area in areas.iter_mut().flatten() {
            let meta = (
                area.logical_filament,
                area.collision_volumes,
                area.flow,
                area.resolution,
            );
            for entry in &mut area.entries {
                clip_tasks.push((entry, meta, Ok(Vec::new())));
            }
        }
        crate::parallel::par_for_each_mut_try(
            &mut clip_tasks,
            cancel,
            |_, (entry, (logical_filament, collision_volumes, flow, resolution), out)| {
                *out = bed_area::clip_plate(
                    traversal,
                    (*logical_filament, *collision_volumes),
                    (std::mem::take(&mut entry.area), no_brim_area.to_vec()),
                    tower_exclusions,
                    (*flow, *resolution),
                );
                Ok(())
            },
        )?;
        for (entry, _, out) in clip_tasks {
            entry.area = out?;
        }
    }
    retain_contacts(&mut areas, object_islands)?;
    if !combine {
        // Brim.cpp:952: `brimAreaMap` is ordered by native ObjectInstanceID
        // (object id, then instance index), not by traversal order.
        let mut order = claim_order(&areas, traversal);
        order.sort_by_key(|&(object_id, copy, area_index, entry_index)| {
            (object_id, copy, area_index, entry_index)
        });
        let mut claimed = Vec::new();
        for (_, _, area_index, entry_index) in order {
            let entry = &mut areas[area_index]
                .as_mut()
                .expect("ordered brim area exists")
                .entries[entry_index];
            let assigned = crate::geometry::difference_ex(&entry.area, &claimed)
                .map_err(super::brim_geometry_error)?;
            claimed.extend(assigned.iter().cloned());
            entry.area = assigned;
        }
    }
    let owner_area_bounds = areas
        .iter()
        .map(|area| area.as_ref().and_then(Area::bounds))
        .collect();
    let mut infill_tasks = Vec::new();
    for area in areas.iter().flatten() {
        for entry in &area.entries {
            if !entry.area.is_empty() {
                infill_tasks.push((area.spacing, &entry.area[..]));
            }
        }
    }
    let infill_paths =
        crate::parallel::par_range_map_ordered_try(infill_tasks.len(), cancel, |idx| {
            let (spacing, entry_area) = infill_tasks[idx];
            crate::brims::ears::paths::from_area(
                entry_area.to_vec(),
                spacing,
                traversal.scale.scaled_delta(0.0125),
                traversal.scale,
            )
        })?;
    let mut infill_iter = infill_paths.into_iter();
    let plans = areas
        .into_iter()
        .map(|area| {
            let mut area = area?;
            let mut instances = Vec::new();
            let mut instance_areas = Vec::new();
            let mut area_all = Vec::new();
            for entry in std::mem::take(&mut area.entries) {
                if entry.area.is_empty() {
                    continue;
                }
                let paths = infill_iter
                    .next()
                    .expect("each non-empty entry produced infill paths");
                instance_areas.push(InstanceArea {
                    copy: entry.copy,
                    area: entry.area.clone(),
                });
                if paths.is_empty() {
                    continue;
                }
                instances.push(InstanceBrim {
                    copy: entry.copy,
                    paths,
                });
                area_all.extend(entry.area);
            }
            if area_all.is_empty() || instances.is_empty() {
                return None;
            }
            let covered_hull = crate::geometry::convex_hull(
                &area_all
                    .iter()
                    .flat_map(|expolygon| expolygon.contour().points().iter().copied())
                    .collect::<Vec<_>>(),
            );
            Some(BrimPlan {
                area: area_all,
                instances,
                instance_areas,
                paths: Vec::new(),
                covered_hull,
                width: area.flow.width,
                spacing: area.flow.spacing,
                height: area.flow.height,
                mm3_per_mm: area.flow.mm3_per_mm,
            })
        })
        .collect();
    Ok(super::GeneratedBrims {
        plans,
        owner_area_bounds,
    })
}

/// `Brim.cpp:725-751`: earlier entries have been retained, later ones only clipped.
pub(super) fn retain_contacts(
    areas: &mut [Option<Area>],
    object_islands: &[ExPolygon],
) -> Result<(), crate::SliceError> {
    let mut entries: Vec<_> = areas
        .iter_mut()
        .flatten()
        .flat_map(|area| {
            let geometry = (area.spacing, area.resolution);
            area.entries.iter_mut().map(move |entry| (entry, geometry))
        })
        .collect();
    for index in 0..entries.len() {
        let (earlier, rest) = entries.split_at_mut(index);
        let ((entry, (spacing, resolution)), later) = rest.split_first_mut().unwrap();
        let other_entries: Vec<_> = earlier
            .iter()
            .chain(later.iter())
            .flat_map(|(other, _)| &other.area)
            .collect();
        entry.area = crate::brims::inner::retain_contact(
            std::mem::take(&mut entry.area),
            object_islands,
            &other_entries,
            *spacing,
            *resolution,
        )?;
    }
    Ok(())
}

pub(super) fn generation_order(traversal: &PreparedPostClassicTraversal) -> Vec<usize> {
    let mut owners = Vec::new();
    let mut centers = Vec::new();
    for index in 0..traversal.objects.len() {
        for shift in instance_shifts(traversal, index) {
            owners.push(index);
            centers.push((shift.x(), shift.y()));
        }
    }
    // Print.cpp:2520-2530: unseeded instance chain, first occurrence of each owner.
    let mut seen = vec![false; traversal.objects.len()];
    super::super::layers::object_order::chain_without_start(&centers)
        .into_iter()
        .map(|instance| owners[instance])
        .filter(|&owner| !std::mem::replace(&mut seen[owner], true))
        .collect()
}

type OwnerAreas = (Vec<InstanceEntry>, Vec<ExPolygon>);

pub(super) struct PlateMasks<'a> {
    pub(super) no_brim_area: &'a mut Vec<ExPolygon>,
    pub(super) object_islands: &'a mut Vec<ExPolygon>,
}

fn instance_shifts(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> impl Iterator<Item = Point> + '_ {
    let (resolved, group) = traversal.print_object_config(object_index);
    let object = &traversal.project.objects()[resolved.source_object_index];
    let scale = traversal.scale;
    let center = crate::project_slice::centering::center(object, group, scale)
        .expect("sliced object retains its raw center");
    group
        .instance_indices
        .iter()
        .map(move |&member| footprint::instance_shift(&object.instances()[member], center, scale))
}

/// `Brim.cpp:622-628`: translate into separate plate-wide clipping and contact collections.
pub(super) fn append_mask(
    plate_mask: &mut Vec<ExPolygon>,
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    mask: &[ExPolygon],
) {
    for shift in instance_shifts(traversal, object_index) {
        plate_mask.extend(translate(mask.to_vec(), shift));
    }
}

/// `Brim.cpp:619-633`: append each copy's translated area whole — no
/// subtraction at append; the map-level claimed-area loop (:953-958)
/// runs after the masks/retention.
pub(super) fn append(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    (area, forbidden): (&[ExPolygon], &[ExPolygon]),
) -> OwnerAreas {
    let mut entries = Vec::new();
    let mut owner_forbidden = Vec::new();
    for (copy, shift) in instance_shifts(traversal, object_index).enumerate() {
        owner_forbidden.extend(translate(forbidden.to_vec(), shift));
        entries.push(InstanceEntry {
            copy,
            area: translate(area.to_vec(), shift),
        });
    }
    (entries, owner_forbidden)
}

pub(super) fn source_object(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> &crate::ProjectObject {
    let source_index = traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity()
        .0;
    &traversal.project.objects()[source_index]
}

pub(super) fn has_brim_points(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> bool {
    source_object(traversal, object_index).has_brim_points()
}

pub(super) fn painted_points(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
) -> Vec<([f32; 2], f32)> {
    source_object(traversal, object_index).brim_ear_centers()
}
