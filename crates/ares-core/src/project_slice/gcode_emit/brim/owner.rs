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

/// The generated collections: per-instance infills, the per-instance
/// plate-frame areas (skirt grouping input, `Brim.cpp:984-996`), the
/// merged-owner path set, and the masked areas (hull source).
type AreaOutput = (
    Vec<InstanceBrim>,
    Vec<InstanceArea>,
    Vec<Vec<crate::geometry::Point>>,
    Vec<ExPolygon>,
);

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

    pub(super) fn finish(
        mut self,
        traversal: &PreparedPostClassicTraversal,
        object_index: usize,
        no_brim_area: &[ExPolygon],
        tower_exclusions: &[ExPolygon],
    ) -> Result<Option<BrimPlan>, crate::SliceError> {
        let (instances, instance_areas, merged_paths, area_all) =
            self.finish_instances(traversal, object_index, no_brim_area, tower_exclusions)?;
        if area_all.is_empty() || (instances.is_empty() && merged_paths.is_empty()) {
            return Ok(None);
        }
        let covered_hull = crate::geometry::convex_hull(
            &area_all
                .iter()
                .flat_map(|expolygon| expolygon.contour().points().iter().copied())
                .collect::<Vec<_>>(),
        );
        Ok(Some(BrimPlan {
            area: area_all,
            instances,
            instance_areas,
            paths: merged_paths,
            covered_hull,
            width: self.flow.width,
            spacing: self.flow.spacing,
            height: self.flow.height,
            mm3_per_mm: self.flow.mm3_per_mm,
        }))
    }

    /// `Brim.cpp:715-721`: subtract the masks before testing contact.
    pub(super) fn clip_entries(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        no_brim_area: &[ExPolygon],
        tower_exclusions: &[ExPolygon],
    ) -> Result<(), crate::SliceError> {
        for entry in &mut self.entries {
            entry.area = bed_area::clip_plate(
                traversal,
                (self.logical_filament, self.collision_volumes),
                (std::mem::take(&mut entry.area), no_brim_area.to_vec()),
                tower_exclusions,
                (self.flow, self.resolution),
            )?;
        }
        Ok(())
    }

    /// `Brim.cpp:1004-1010`: per map entry — one `makeBrimInfill` per
    /// entry's (already masked and claimed) area.
    fn finish_instances(
        &mut self,
        traversal: &PreparedPostClassicTraversal,
        _object_index: usize,
        _no_brim_area: &[ExPolygon],
        _tower_exclusions: &[ExPolygon],
    ) -> Result<AreaOutput, crate::SliceError> {
        let mut instances = Vec::new();
        let mut instance_areas = Vec::new();
        let mut area_all = Vec::new();
        for entry in std::mem::take(&mut self.entries) {
            if entry.area.is_empty() {
                continue;
            }
            instance_areas.push(InstanceArea {
                copy: entry.copy,
                area: entry.area.clone(),
            });
            let paths = self.infill(&entry.area, traversal)?;
            if paths.is_empty() {
                continue;
            }
            instances.push(InstanceBrim {
                copy: entry.copy,
                paths,
            });
            area_all.extend(entry.area);
        }
        Ok((instances, instance_areas, Vec::new(), area_all))
    }

    /// `makeBrimInfill` over one area; Brim.cpp:820 keeps the fractional
    /// lattice resolution.
    fn infill(
        &self,
        area: &[ExPolygon],
        traversal: &PreparedPostClassicTraversal,
    ) -> Result<Vec<Vec<crate::geometry::Point>>, crate::SliceError> {
        crate::brims::ears::paths::from_area(
            area.to_vec(),
            self.spacing,
            traversal.scale.scaled_delta(0.0125),
            traversal.scale,
        )
    }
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
